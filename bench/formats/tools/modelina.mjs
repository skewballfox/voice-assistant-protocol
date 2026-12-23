// Generates message types from an AsyncAPI document with Modelina, the official tool for this.
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {
  GO_COMMON_PRESET, GoGenerator, PYTHON_PYDANTIC_PRESET, PythonGenerator, RustGenerator, RUST_COMMON_PRESET,
} from '@asyncapi/modelina';
import {Parser} from '@asyncapi/parser';

const [file, out] = process.argv.slice(2);
const {document} = await new Parser().parse(readFileSync(file, 'utf8'), {source: resolve(file)});
const languages = {
  go: [new GoGenerator({presets: [{preset: GO_COMMON_PRESET, options: {addJsonTag: true}}]}), {packageName: 'vapasync'}],
  python: [new PythonGenerator({presets: [PYTHON_PYDANTIC_PRESET]}), {}],
  rust: [new RustGenerator({presets: [{preset: RUST_COMMON_PRESET, options: {implementDefault: false, implementNew: false}}]}), {}],
};
for (const [name, [generator, options]] of Object.entries(languages)) {
  mkdirSync(`${out}/${name}`, {recursive: true});
  for (const m of await generator.generateCompleteModels(document, options)) {
    if (!m.modelName) continue;
    // Python's import lines expect these names.
    const python = m.modelName.replace(/(?<!^)(?=[A-Z])/g, '_').toLowerCase();
    writeFileSync(`${out}/${name}/${{go: `${m.modelName}.go`, python: `${python}.py`, rust: `${m.modelName}.rs`}[name]}`, m.result);
  }
}
