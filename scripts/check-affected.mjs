// Checks the public list of affected versions, security/affected.json, and the
// shared examples. The rules and their numbers are in
// specs/001-version-check/contracts/own-list.md, under "A reader must refuse".
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const examples = join(root, "security", "examples");

class Refused extends Error {
  constructor(rule, message) {
    super(`rule ${rule}: ${message}`);
    this.rule = rule;
  }
}

const refuseIf = (condition, rule, message) => {
  if (condition) throw new Refused(rule, message);
};
const isObject = (value) =>
  typeof value === "object" && value !== null && !Array.isArray(value);
const isText = (value) => typeof value === "string" && value.trim() !== "";
const isTextList = (value) => Array.isArray(value) && value.every(isText);

function checkFields(value, fields, where) {
  refuseIf(!isObject(value), 2, `${where} isn't an object`);
  for (const name of Object.keys(value))
    refuseIf(!Object.hasOwn(fields, name), 2, `${where} has an unknown field, ${name}`);
  for (const [name, valid] of Object.entries(fields)) {
    refuseIf(!Object.hasOwn(value, name), 2, `${where} has no ${name}`);
    refuseIf(!valid(value[name]), 2, `${where} has a wrong ${name}`);
  }
}

function countFields(value) {
  if (Array.isArray(value)) return value.reduce((sum, item) => sum + countFields(item), 0);
  if (!isObject(value)) return 0;
  return Object.keys(value).length + countFields(Object.values(value));
}

// JSON.parse silently keeps the last of two fields with the same name. In valid
// JSON, only a field name is a string followed by a colon, so counts must agree.
function hasRepeatedField(text, value) {
  const names = [...text.matchAll(/"(?:[^"\\]|\\.)*"(\s*:)?/g)].filter((match) => match[1]);
  return names.length !== countFields(value);
}

function version(text) {
  const match = /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.exec(text);
  refuseIf(!match, 4, `"${text}" isn't three plain numbers`);
  return match.slice(1).map(BigInt);
}

function compare(left, right) {
  const [a, b] = [version(left), version(right)];
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  return 0;
}

function check(text, tags) {
  refuseIf(text === null, 1, "the file is missing");
  let list;
  try {
    list = JSON.parse(text);
  } catch {
    throw new Refused(1, "the file isn't valid JSON");
  }
  refuseIf(!isObject(list) || list.format !== 1, 1, "the format isn't 1");
  refuseIf(hasRepeatedField(text, list), 2, "a field is repeated");
  checkFields(
    list,
    { format: Number.isInteger, releases: Array.isArray, problems: Array.isArray },
    "the list",
  );
  for (const release of list.releases)
    checkFields(release, { version: isText, fixes: isTextList }, "a release");
  for (const problem of list.problems) {
    checkFields(
      problem,
      {
        id: (id) => isText(id) && /^KC-[0-9]{4}-[0-9]{3}$/.test(id),
        rehearsal: (value) => typeof value === "boolean",
        summary: isText,
        packages: (value) => Array.isArray(value) && value.length > 0,
        affected: (value) => Array.isArray(value) && value.length > 0,
        fixed: isText,
        advisory: (value) => value === null || (isText(value) && /^https:\/\/\S+$/.test(value)),
      },
      "a problem",
    );
    for (const item of problem.packages) {
      checkFields(item, { kind: isText, name: isText }, `a package of ${problem.id}`);
      const known =
        (item.kind === "rust" && /^kafkade-[a-z0-9-]+$/.test(item.name)) ||
        (item.kind === "swift" && item.name === "KafkadeKit");
      refuseIf(!known, 2, `${problem.id} names an unknown package`);
    }
    for (const range of problem.affected)
      checkFields(range, { from: isText, before: isText }, `a range of ${problem.id}`);
  }

  for (const release of list.releases) version(release.version);
  for (const problem of list.problems) {
    version(problem.fixed);
    for (const range of problem.affected) [range.from, range.before].forEach(version);
  }

  const problems = new Map(list.problems.map((problem) => [problem.id, problem]));
  refuseIf(problems.size !== list.problems.length, 3, "a problem is repeated");
  list.releases.forEach((release, i) =>
    refuseIf(
      i > 0 && compare(list.releases[i - 1].version, release.version) >= 0,
      3,
      `release ${release.version} is repeated or out of order`,
    ),
  );

  for (const { id, affected } of list.problems)
    for (const range of affected)
      refuseIf(compare(range.from, range.before) >= 0, 5, `${id} has an empty or backwards range`);

  const releases = new Map(list.releases.map((release) => [release.version, release]));
  for (const { id, affected, fixed } of list.problems) {
    const inside = affected.some(
      (range) => compare(range.from, fixed) <= 0 && compare(fixed, range.before) < 0,
    );
    refuseIf(inside, 6, `the fix for ${id} is itself affected`);
    refuseIf(!releases.has(fixed), 6, `the fix for ${id} isn't a release`);
  }

  for (const release of list.releases)
    for (const id of release.fixes)
      refuseIf(!problems.has(id), 7, `release ${release.version} fixes an unknown problem`);
  for (const { id, fixed } of list.problems)
    refuseIf(!releases.get(fixed).fixes.includes(id), 7, `release ${fixed} doesn't name ${id}`);

  const releaseTags = new Set(tags.filter((tag) => /^v[0-9]/.test(tag)));
  for (const tag of releaseTags)
    refuseIf(!releases.has(tag.slice(1)), 8, `the tag ${tag} has no release entry`);
  const untagged = list.releases.filter((release) => !releaseTags.has(`v${release.version}`));
  refuseIf(untagged.length > 1, 8, "more than one release has no tag");

  for (const { id, rehearsal, summary, packages } of list.problems) {
    if (!rehearsal) continue;
    refuseIf(!summary.startsWith("REHEARSAL"), 9, `${id} isn't marked as a rehearsal`);
    const real = packages.some(
      ({ kind, name }) => kind === "rust" && name !== "kafkade-rehearsal",
    );
    refuseIf(real, 9, `${id} is a rehearsal that names a real package`);
  }
}

function result(file, tags) {
  try {
    check(existsSync(file) ? readFileSync(file, "utf8") : null, tags);
    return null;
  } catch (error) {
    if (error instanceof Refused) return error;
    throw error;
  }
}

function realTags() {
  const output = execFileSync("git", ["ls-remote", "--tags", "--refs", "origin"], {
    cwd: root,
    encoding: "utf8",
    timeout: 60_000,
  });
  return output
    .split("\n")
    .filter(Boolean)
    .map((line) => line.split("\t")[1].replace("refs/tags/", ""));
}

const failures = [];
let count = 0;
for (const expected of ["accept", "refuse"]) {
  for (const name of readdirSync(join(examples, expected)).sort()) {
    const folder = join(examples, expected, name);
    const tags = readFileSync(join(folder, "tags.txt"), "utf8").split("\n").filter(Boolean);
    const refused = result(join(folder, "affected.json"), tags);
    count += 1;
    if (expected === "accept" && refused)
      failures.push(`examples/accept/${name} was refused: ${refused.message}`);
    // A refused example starts with the number of the rule it breaks.
    if (expected === "refuse" && refused?.rule !== Number.parseInt(name, 10))
      failures.push(`examples/refuse/${name} gave ${refused?.message ?? "no refusal"}`);
  }
}

const refused = result(join(root, "security", "affected.json"), realTags());
if (refused) failures.push(`security/affected.json: ${refused.message}`);

if (failures.length > 0) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`security/affected.json is valid, and all ${count} examples behave as expected.`);
