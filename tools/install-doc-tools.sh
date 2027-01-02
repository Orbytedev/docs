#!/usr/bin/env bash
set -euo pipefail

version=1.17.0
sha256=75419ef4f446fc1c24ef12514b574e66e898ee6f527c6ae2ad84f91a905823c2
file="doxygen-$version.linux.bin.tar.gz"
cd "$RUNNER_TEMP"
curl --fail --silent --show-error --location --retry 3 --remote-name \
  "https://github.com/doxygen/doxygen/releases/download/Release_${version//./_}/$file"
echo "$sha256  $file" | sha256sum --check
tar --extract --gzip --file "$file" "doxygen-$version/bin/doxygen"
echo "$RUNNER_TEMP/doxygen-$version/bin" >>"$GITHUB_PATH"

version=4.4
sha256=598b9d405ed88112abb08a41189d750584e7eece86e89e97787777dea19401a0
file="dita-ot-$version.zip"
curl --fail --silent --show-error --location --retry 3 --remote-name \
  "https://github.com/dita-ot/dita-ot/releases/download/$version/$file"
echo "$sha256  $file" | sha256sum --check
unzip -q "$file"
echo "$RUNNER_TEMP/dita-ot-$version/bin" >>"$GITHUB_PATH"
