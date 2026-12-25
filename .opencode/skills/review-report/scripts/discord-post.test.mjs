import test from "node:test";
import assert from "node:assert/strict";
import { buildContent, formatJst, parseReport, validateWebhook } from "./discord-post.mjs";

const META = {
  target: "pr-238",
  pr: 238,
  head: "6c22570",
  summary: ["WaasephisFishingPlus: 重要6 / 軽微4"],
};

function report(meta, body = "# PR #238 レビュー結果\n") {
  return `---\n${JSON.stringify(meta, null, 2)}\n---\n\n${body}`;
}

test("parseReport returns meta and body", () => {
  const { meta, body } = parseReport(report(META));
  assert.equal(meta.target, "pr-238");
  assert.equal(meta.pr, 238);
  assert.equal(body, "# PR #238 レビュー結果\n");
});

test("parseReport rejects missing front-matter", () => {
  assert.throws(() => parseReport("# report\n"), /front-matter not found/);
});

test("parseReport rejects unterminated front-matter", () => {
  assert.throws(() => parseReport(`---\n${JSON.stringify(META)}\n`), /not terminated/);
});

test("parseReport rejects invalid JSON", () => {
  assert.throws(() => parseReport("---\n{ nope }\n---\n\nbody\n"), /not valid JSON/);
});

test("parseReport requires target", () => {
  const { target, ...rest } = META;
  assert.throws(() => parseReport(report(rest)), /target is required/);
});

test("parseReport requires summary", () => {
  const { summary, ...rest } = META;
  assert.throws(() => parseReport(report(rest)), /summary must be a non-empty array/);
});

test("parseReport rejects empty summary", () => {
  assert.throws(() => parseReport(report({ ...META, summary: [] })), /at least one item/);
});

test("parseReport rejects bullet prefix in summary", () => {
  assert.throws(() => parseReport(report({ ...META, summary: ["・test"] })), /leading '・'/);
});

test("parseReport rejects invalid head", () => {
  assert.throws(() => parseReport(report({ ...META, head: "abc" })), /head must be/);
});

test("parseReport rejects non-integer pr", () => {
  assert.throws(() => parseReport(report({ ...META, pr: "238" })), /pr must be/);
});

test("buildContent renders header and summary", () => {
  const content = buildContent(META, {
    number: 238,
    title: "翻訳を修正・更新1（d5991様より）",
    url: "https://github.com/ExternalLocalizer/TMLHonyaku/pull/238",
    author: { login: "eva828" },
    createdAt: "2026-10-14T10:09:23Z",
    additions: 8069,
    deletions: 8064,
    changedFiles: 11,
  });
  const lines = content.split("\n");
  assert.equal(lines[0], "**PR #238: 翻訳を修正・更新1（d5991様より）**");
  assert.equal(lines[1], "<https://github.com/ExternalLocalizer/TMLHonyaku/pull/238>");
  assert.equal(lines[2], "投稿者: eva828");
  assert.equal(lines[3], "作成日時: 2026-10-14 19:09 JST");
  assert.equal(lines[4], "差分: +8,069 / -8,064 / 変更ファイル 11");
  assert.equal(lines[6], "**レビュー概要**");
  assert.equal(lines[7], "・WaasephisFishingPlus: 重要6 / 軽微4");
});

test("formatJst uses Asia/Tokyo", () => {
  assert.equal(formatJst("2026-10-14T10:09:23Z"), "2026-10-14 19:09 JST");
});

test("formatJst rejects invalid dates", () => {
  assert.throws(() => formatJst("not-a-date"), /invalid PR createdAt/);
});

test("validateWebhook accepts discord.com and its subdomains", () => {
  for (const host of ["discord.com", "ptb.discord.com", "canary.discord.com"]) {
    const url = validateWebhook(`https://${host}/api/webhooks/123/token`);
    assert.equal(url.hostname, host);
  }
});

test("validateWebhook rejects non-Discord hosts", () => {
  assert.throws(
    () => validateWebhook("https://discord.com.evil.example/api/webhooks/123/token"),
    /must be a Discord webhook URL/,
  );
  assert.throws(
    () => validateWebhook("https://evil-discord.com/api/webhooks/123/token"),
    /must be a Discord webhook URL/,
  );
});

test("validateWebhook rejects non-https URLs", () => {
  assert.throws(
    () => validateWebhook("http://discord.com/api/webhooks/123/token"),
    /must be a Discord webhook URL/,
  );
});

test("validateWebhook rejects non-webhook paths", () => {
  assert.throws(
    () => validateWebhook("https://discord.com/api/v10/webhooks/123/token"),
    /must be a Discord webhook URL/,
  );
});

test("validateWebhook rejects invalid URLs", () => {
  assert.throws(() => validateWebhook("not a url"), /not a valid URL/);
});
