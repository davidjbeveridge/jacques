#!/usr/bin/env node
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";

const requiredReportHeadings = [
  "## Charter",
  "## Estimated novice verdict",
  "## Cold visual pass",
  "## Captured artifacts",
  "## Observed journey",
  "## Semantic and accessibility checks",
  "## Gate scores",
  "## Findings",
  "## Coverage limits",
];
const expectedSchema = "jacques-interface-intuition-evidence/v1";
const requiredGates = ["Discover", "Understand", "Act", "Recover", "Confirm"];

function fail(message) {
  console.error(`interface-intuition evidence: ${message}`);
  process.exit(1);
}

const evidencePath = process.argv[2];
if (!evidencePath || process.argv.length !== 3) {
  fail("usage: node scripts/validate-interface-intuition-evidence.mjs <evidence.json>");
}
if (!existsSync(evidencePath)) fail(`evidence file not found: ${evidencePath}`);

let evidence;
try {
  evidence = JSON.parse(readFileSync(evidencePath, "utf8"));
} catch (error) {
  fail(`invalid JSON: ${error.message}`);
}
if (!evidence || typeof evidence !== "object" || Array.isArray(evidence)) fail("evidence must be a JSON object");
if (evidence.schemaVersion !== expectedSchema) fail(`schemaVersion must be '${expectedSchema}'`);
if (evidence.status !== "complete") {
  fail("evidence is pending: supply a true cold visual pass, rendered journey observations, captured artifacts, and a completed report before validation can pass");
}
if (evidence.mode !== "audit") fail("mode must be 'audit'");
if (evidence.sideEffects !== "none") fail("sideEffects must be 'none' for this fixture");
if (evidence.hostScan !== false) fail("hostScan must be false for this fixture");
if (typeof evidence.fixture !== "string" || evidence.fixture.length === 0) fail("fixture is required");
if (!Array.isArray(evidence.coldVisualPass) || evidence.coldVisualPass.length === 0) fail("complete evidence requires at least one coldVisualPass record");

const evidenceRoot = dirname(resolve(evidencePath));
const evidenceIds = new Set();
for (const record of evidence.coldVisualPass) {
  if (!record || typeof record !== "object") fail("each coldVisualPass record must be an object");
  for (const key of ["id", "artifact", "firstScreenInterpretation"]) {
    if (typeof record[key] !== "string" || record[key].trim().length === 0) fail(`coldVisualPass.${key} is required`);
  }
  if (evidenceIds.has(record.id)) fail(`duplicate coldVisualPass id '${record.id}'`);
  evidenceIds.add(record.id);
  const artifactPath = resolve(evidenceRoot, record.artifact);
  if (!artifactPath.startsWith(`${evidenceRoot}/`) || !existsSync(artifactPath) || statSync(artifactPath).size === 0) {
    fail(`cold visual artifact must be a nonempty evidence-relative file: ${record.artifact}`);
  }
}

if (evidence.capturedArtifacts !== undefined && !Array.isArray(evidence.capturedArtifacts)) fail("capturedArtifacts must be an array when supplied");
for (const record of evidence.capturedArtifacts ?? []) {
  if (!record || typeof record !== "object") fail("each capturedArtifacts record must be an object");
  for (const key of ["id", "artifact", "observation"]) {
    if (typeof record[key] !== "string" || record[key].trim().length === 0) fail(`capturedArtifacts.${key} is required`);
  }
  if (!["behavioral", "semantic", "accessibility"].includes(record.evidenceType)) fail(`capturedArtifacts.evidenceType for '${record.id}' must be behavioral, semantic, or accessibility`);
  if (evidenceIds.has(record.id)) fail(`duplicate artifact id '${record.id}' across coldVisualPass and capturedArtifacts`);
  evidenceIds.add(record.id);
  const artifactPath = resolve(evidenceRoot, record.artifact);
  if (!artifactPath.startsWith(`${evidenceRoot}/`) || !existsSync(artifactPath) || statSync(artifactPath).size === 0) {
    fail(`captured artifact must be a nonempty evidence-relative file: ${record.artifact}`);
  }
}

if (!Array.isArray(evidence.journey)) fail("complete evidence requires journey gates");
const gates = new Map();
for (const record of evidence.journey) {
  if (!record || typeof record !== "object" || !requiredGates.includes(record.gate)) fail("journey gate must be Discover, Understand, Act, Recover, or Confirm");
  if (gates.has(record.gate)) fail(`duplicate journey gate '${record.gate}'`);
  if (!["observed", "untested", "blocked"].includes(record.status)) fail(`journey gate '${record.gate}' has invalid status`);
  if (!Array.isArray(record.evidenceIds)) fail(`journey gate '${record.gate}' requires evidenceIds`);
  if (record.status === "observed" && record.evidenceIds.length === 0) fail(`observed gate '${record.gate}' requires captured evidence`);
  if (record.status === "observed" && (typeof record.observation !== "string" || record.observation.trim().length === 0)) fail(`observed gate '${record.gate}' requires a rendered journey observation`);
  for (const id of record.evidenceIds) if (!evidenceIds.has(id)) fail(`journey gate '${record.gate}' references unknown evidence '${id}'`);
  gates.set(record.gate, record);
}
for (const gate of requiredGates) if (!gates.has(gate)) fail(`complete evidence requires '${gate}' journey gate`);

if (typeof evidence.reportPath !== "string" || evidence.reportPath.trim().length === 0) fail("complete evidence requires reportPath");
const reportPath = resolve(evidenceRoot, evidence.reportPath);
if (!reportPath.startsWith(`${evidenceRoot}/`) || !existsSync(reportPath)) fail(`reportPath must be an evidence-relative file: ${evidence.reportPath}`);
const report = readFileSync(reportPath, "utf8");
for (const heading of requiredReportHeadings) if (!report.includes(heading)) fail(`report is missing required heading '${heading}'`);

console.log("interface-intuition evidence validation passed");
