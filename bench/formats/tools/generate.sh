#!/bin/sh
# Generates code from both contracts into gen/, which is not kept in git.
set -eu
cd "$(dirname "$0")/.."
python3 -I conversations/make.py
rm -rf gen work/include && mkdir -p gen/python gen/go gen/modelina work
(cd protobuf && ../node_modules/.bin/buf export . -o ../work/include)
.venv/bin/python -m grpc_tools.protoc -Iwork/include --python_out=gen/python --pyi_out=gen/python \
  --include_imports --descriptor_set_out=gen/vap.binpb \
  vap/v1alpha1/vap.proto buf/validate/validate.proto

# Go. The generator is built from the version in go.mod.
# The second generator is the small general tool in go/protoc-gen-go-call.
(cd go && go build -o ../work/ google.golang.org/protobuf/cmd/protoc-gen-go ./protoc-gen-go-call)
go_code() {
  .venv/bin/python -m grpc_tools.protoc "$1" --plugin=work/protoc-gen-go --plugin=work/protoc-gen-go-call \
    --go_out=gen/go --go_opt=module=vap-formats/gen --go-call_out=gen/go --go-call_opt=module=vap-formats/gen "$2"
}
go_code -Iwork/include vap/v1alpha1/vap.proto
go_code -Iunrelated library.proto
.venv/bin/python -m grpc_tools.protoc -Iunrelated --include_imports --descriptor_set_out=gen/library.binpb library.proto

# `loose` leaves out one rule ("text or audio, not both"), because that rule gives worse code.
node tools/modelina.mjs asyncapi/vap.yaml gen/modelina
grep -v "oneOf: \[{required: \[text\]}" asyncapi/vap.yaml >work/loose.yaml
node tools/modelina.mjs work/loose.yaml gen/loose

# Go wants all code of one module below go.mod.
rm -rf go/gen && mkdir -p go/gen && cp -r gen/go/* go/gen/ && cp -r gen/modelina/go go/gen/vapasync
