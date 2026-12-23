// Checks AsyncAPI documents with the official parser. Prints one JSON line for each file: its errors.
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {Parser} from '@asyncapi/parser';
import {ProtoBuffSchemaParser} from '@asyncapi/protobuf-schema-parser';

const parser = new Parser();
parser.registerSchemaParser(ProtoBuffSchemaParser());
for (const file of process.argv.slice(2)) {
  let errors;
  try {
    const {diagnostics} = await parser.parse(readFileSync(file, 'utf8'), {source: resolve(file)});
    errors = diagnostics.filter(d => d.severity === 0).map(d => `${d.path.join('.')}: ${d.message}`);
  } catch (e) {
    errors = [String(e)];
  }
  console.log(JSON.stringify({file, errors}));
}
