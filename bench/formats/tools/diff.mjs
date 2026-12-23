// Compares AsyncAPI documents with the first one, using the official tool. Prints one JSON line for each.
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {Parser} from '@asyncapi/parser';
import {diff} from '@asyncapi/diff';

const parser = new Parser();
const load = async f => {
  const {document, diagnostics} = await parser.parse(readFileSync(f, 'utf8'), {source: resolve(f)});
  if (!document) throw new Error(`${f}: ${diagnostics.map(d => d.message).join('; ')}`);
  return document.json();
};
const [base, ...others] = process.argv.slice(2);
const old = await load(base);
for (const f of others) {
  const d = diff(old, await load(f));
  const paths = x => x.map(c => `${c.action} ${c.path}`);
  const count = x => ({count: x.length, first: paths(x).slice(0, 2)});
  console.log(JSON.stringify({breaking: d.breaking().length, nonBreaking: count(d.nonBreaking()), unclassified: count(d.unclassified()), first: paths(d.breaking()).slice(0, 2)}));
}
