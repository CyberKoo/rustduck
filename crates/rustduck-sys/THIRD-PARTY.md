# Third-Party Notices

rustduck itself is distributed under the BSD 3-Clause License; see the repository
`LICENSE` file. This file records the licenses of third-party software that
rustduck depends on. It ships inside the `rustduck-sys` package so that the
notices travel with the crate that contains the TSDuck-derived native adapters.

## TSDuck

rustduck is a Rust binding for [TSDuck](https://tsduck.io/). The `rustduck-sys`,
`rustduck-core`, and `rustduck` crates compile against the TSDuck 3.44.x
development headers and link the TSDuck shared library that the user installs.
rustduck redistributes no TSDuck source code and no TSDuck binaries.

The `rustduck-ext-transport-stream` and `rustduck-ext-resync` crates are pure
Rust. They contain no third-party code and link no TSDuck.

TSDuck is distributed under the BSD 2-Clause License. The following text is
reproduced from TSDuck's `LICENSE.txt`:

```text
BSD 2-Clause License

Copyright (c) 2005-2026, Thierry Lelegard
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Redistributing a TSDuck binary

BSD 2-Clause condition 2 governs a product that redistributes a binary including
TSDuck. Such a product reproduces TSDuck's copyright notice, its list of
conditions, and its disclaimer in its documentation or other materials. rustduck
redistributes no TSDuck binary, so this duty reaches products that bundle TSDuck
together with rustduck.

### Other software bundled with TSDuck

TSDuck's own `OTHERS.txt` documents further software bundled in TSDuck's binary
installers: DTAPI (proprietary, from DekTec Digital Video B.V.), LIBSRT
(MPL-2.0), LIBRIST (BSD-2-Clause), LibVatek (BSD-2-Clause), and Small Deflate
(MIT or public domain). TSDuck source code includes none of these, and rustduck
redistributes none of them. A product that bundles a TSDuck binary takes on the
corresponding notices.

## License compatibility

BSD 2-Clause imposes the attribution duties stated above and no copyleft duty.
It is compatible with rustduck's BSD 3-Clause license, which carries the same
attribution duties plus a trademark clause.
