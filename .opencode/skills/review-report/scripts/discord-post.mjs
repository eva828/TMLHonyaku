#!/usr/bin/env node
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const SKILL_DIR = path.resolve(HERE, "..");
const REPO_ROOT = path.resolve(SKILL_DIR, "../../..");
const REVIEWS_DIR = path.join(REPO_ROOT, ".opencode", "reviews");
const SEND_LOG = path.join(REVIEWS_DIR, "send-log.json");
const WEBHOOK_FILE =
  process.env.TMLHONYAKU_WEBHOOK_FILE ??
  path.join(os.homedir(), ".config", "tmlhonyaku", "webhook.local");
const MAX_CONTENT = 2000;

function usage() {
  console.error("usage: node discord-post.mjs --file <report.md> [--dry-run] [--force]");
  process.exit(2);
}

function parseArgs(argv) {
  const options = { file: null, dryRun: false, force: false };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--dry-run") options.dryRun = true;
    else if (arg === "--force") options.force = true;
    else if (arg === "--file") options.file = argv[++i];
    else usage();
  }
  if (!options.file) usage();
  return options;
}

export function parseReport(text) {
  if (!text.startsWith("---\n")) {
    throw new Error("front-matter not found: report must start with '---'");
  }
  const end = text.indexOf("\n---\n", 4);
  if (end < 0) {
    throw new Error("front-matter not terminated: closing '---' not found");
  }
  let meta;
  try {
    meta = JSON.parse(text.slice(4, end));
  } catch (err) {
    throw new Error(`front-matter is not valid JSON: ${err.message}`);
  }
  if (typeof meta.target !== "string" || meta.target === "") {
    throw new Error("front-matter.target is required");
  }
  if (!Array.isArray(meta.summary) || meta.summary.some((s) => typeof s !== "string" || s === "")) {
    throw new Error("front-matter.summary must be a non-empty array of strings");
  }
  if (!Array.isArray(meta.summary) || meta.summary.length === 0) {
    throw new Error("front-matter.summary must contain at least one item");
  }
  if (meta.summary.some((s) => s.startsWith("・") || s.includes("\n"))) {
    throw new Error("front-matter.summary items must be single lines without a leading '・'");
  }
  if (typeof meta.head !== "string" || !/^[0-9a-f]{7,40}$/.test(meta.head)) {
    throw new Error("front-matter.head must be a 7-40 character hex commit id");
  }
  if (meta.pr !== undefined && (!Number.isInteger(meta.pr) || meta.pr <= 0)) {
    throw new Error("front-matter.pr must be a positive integer");
  }
  return { meta, body: text.slice(end + 5).replace(/^\n/, "") };
}

class WebhookNotConfiguredError extends Error {
  constructor() {
    super(`webhook is not configured: ${WEBHOOK_FILE}`);
    this.code = "WEBHOOK_NOT_CONFIGURED";
  }
}

export function validateWebhook(value) {
  let url;
  try {
    url = new URL(value);
  } catch {
    throw new Error("webhook is not a valid URL");
  }
  const isDiscordHost =
    url.hostname === "discord.com" || url.hostname.endsWith(".discord.com");
  if (
    url.protocol !== "https:" ||
    !isDiscordHost ||
    !url.pathname.startsWith("/api/webhooks/")
  ) {
    throw new Error("webhook must be a Discord webhook URL (https://discord.com/api/webhooks/...)");
  }
  return url;
}

function resolveWebhook({ required }) {
  if (fs.existsSync(WEBHOOK_FILE)) {
    const value = fs.readFileSync(WEBHOOK_FILE, "utf8").trim();
    if (value) return validateWebhook(value);
  }
  if (required) throw new WebhookNotConfiguredError();
  return null;
}

function fetchPr(pr) {
  const raw = execFileSync(
    "gh",
    [
      "pr",
      "view",
      String(pr),
      "--json",
      "number,title,url,author,createdAt,additions,deletions,changedFiles,headRefOid",
    ],
    { encoding: "utf8" },
  );
  return JSON.parse(raw);
}

export function formatJst(iso) {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    throw new Error(`invalid PR createdAt: ${iso}`);
  }
  return (
    new Intl.DateTimeFormat("ja-JP", {
      timeZone: "Asia/Tokyo",
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    })
      .format(date)
      .replace(/\//g, "-") + " JST"
  );
}

export function buildContent(meta, pr) {
  const author = pr.author?.login ?? "unknown";
  const lines = [
    `**PR #${pr.number}: ${pr.title}**`,
    `<${pr.url}>`,
    `投稿者: ${author}`,
    `作成日時: ${formatJst(pr.createdAt)}`,
    `差分: +${pr.additions.toLocaleString("en-US")} / -${pr.deletions.toLocaleString("en-US")} / 変更ファイル ${pr.changedFiles}`,
    "",
    "**レビュー概要**",
    ...meta.summary.map((item) => `・${item}`),
  ];
  return lines.join("\n");
}

function readSendLog() {
  if (!fs.existsSync(SEND_LOG)) return {};
  const raw = fs.readFileSync(SEND_LOG, "utf8");
  if (raw.trim() === "") return {};
  const parsed = JSON.parse(raw);
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    throw new Error(`${SEND_LOG} is not a JSON object`);
  }
  return parsed;
}

function writeSendLog(log) {
  fs.mkdirSync(REVIEWS_DIR, { recursive: true });
  const tmp = `${SEND_LOG}.tmp`;
  fs.writeFileSync(tmp, `${JSON.stringify(log, null, 2)}\n`, "utf8");
  fs.renameSync(tmp, SEND_LOG);
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function postOnce(webhook, payload, filename, body) {
  const url = new URL(webhook);
  url.searchParams.set("wait", "true");
  const form = new FormData();
  form.append("payload_json", JSON.stringify(payload));
  form.append("files[0]", new Blob([body], { type: "text/markdown" }), filename);
  return fetch(url, { method: "POST", body: form });
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  const reportPath = path.resolve(options.file);
  const text = fs.readFileSync(reportPath, "utf8");
  const { meta, body } = parseReport(text);

  if (meta.pr === undefined) {
    throw new Error(`target '${meta.target}' is not a PR review; only PR reviews are sent to Discord`);
  }

  const webhook = resolveWebhook({ required: !options.dryRun });

  const pr = fetchPr(meta.pr);

  const log = readSendLog();
  const previous = log[meta.target];
  if (previous && previous.head === meta.head && !options.force) {
    console.log(
      JSON.stringify({
        ok: true,
        skipped: true,
        reason: "already sent for this head",
        target: meta.target,
        message_id: previous.message_id,
        sent_at: previous.sent_at,
      }),
    );
    return;
  }

  if (!pr.headRefOid.startsWith(meta.head) && !options.force) {
    throw new Error(
      `head mismatch: report was written for ${meta.head} but PR #${meta.pr} is now ${pr.headRefOid.slice(0, 7)} (re-review or pass --force)`,
    );
  }

  const content = buildContent(meta, pr);
  if (content.length > MAX_CONTENT) {
    throw new Error(`message content is ${content.length} characters, limit is ${MAX_CONTENT}`);
  }

  const filename = `PR-${meta.pr}.md`;

  if (options.dryRun) {
    console.log(content);
    console.log(
      `\n--- ${content.length} chars, attachment: ${filename} (${Buffer.byteLength(body, "utf8")} bytes), webhook: ${webhook ? "configured" : "not configured"}`,
    );
    return;
  }

  const infoResponse = await fetch(webhook);
  if (!infoResponse.ok) {
    throw new Error(`webhook validation failed: HTTP ${infoResponse.status}`);
  }
  const info = await infoResponse.json();

  const payload = {
    content,
    allowed_mentions: { parse: [] },
    attachments: [{ id: 0, filename, description: `PR #${meta.pr} review (full)` }],
  };

  let lastError;
  for (let attempt = 1; attempt <= 3; attempt++) {
    let response;
    try {
      response = await postOnce(webhook, payload, filename, body);
    } catch (err) {
      lastError = err;
      if (attempt < 3) await sleep(1000 * attempt);
      continue;
    }
    const responseText = await response.text();
    if (response.ok) {
      const message = JSON.parse(responseText);
      log[meta.target] = {
        message_id: message.id,
        head: meta.head,
        sent_at: new Date().toISOString(),
      };
      writeSendLog(log);
      console.log(
        JSON.stringify({
          ok: true,
          id: message.id,
          channel_id: message.channel_id,
          attachment: message.attachments?.[0]?.filename ?? null,
          webhook: info.name ?? null,
        }),
      );
      return;
    }
    if (response.status === 429) {
      let retryAfter = 1;
      try {
        retryAfter = JSON.parse(responseText).retry_after ?? 1;
      } catch {
        retryAfter = 1;
      }
      await sleep(Math.ceil((retryAfter + 0.25) * 1000));
      lastError = new Error("rate limited");
      continue;
    }
    if (response.status >= 500) {
      lastError = new Error(`HTTP ${response.status}`);
      if (attempt < 3) await sleep(1000 * attempt);
      continue;
    }
    throw new Error(`Discord rejected the message: HTTP ${response.status} ${responseText}`);
  }
  throw new Error(`failed after retries: ${lastError?.message ?? "unknown"}`);
}

const invokedDirectly =
  process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href;

if (invokedDirectly) {
  main().catch((err) => {
    console.error(`error: ${err.message}`);
    process.exit(err.code === "WEBHOOK_NOT_CONFIGURED" ? 3 : 1);
  });
}
