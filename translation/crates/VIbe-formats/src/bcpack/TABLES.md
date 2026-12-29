# Where `blockpack-tables.bin` comes from

BCPack is the texture compression of a console's storage hardware. The file (77,982 bytes) has the format's constants: every stream of every title is
unpacked with the same ones, and none can be unpacked without them. It has no texture, shader or program in it.

| Bytes | What | Origin |
|---|---|---|
| 0 to 2,303 | the frequencies of the entropy decoder's models | The same numbers as in Microsoft's published reference decoder, [silicon-rans](https://github.com/microsoft/silicon-rans) (MIT). All 704 in use were compared. |
| 2,304 to 77,981 | index ranks, BC7 control codes, and the 255 blocks per format that stand before a stream's first | Constants of the format, passed on by the ports that decode it. The open format research at [bcpack-rs](https://github.com/Ahmet-Dedeler/bcpack-rs) publishes tables of the same kinds. Who first read them out, and of what, is not recorded there. |

It is not taken from a title: samples of every part of it were looked for in the program files of a test title, and none was there.

These numbers are not this project's work, and the project's licence does not cover them.

## Notice for the numbers from silicon-rans

MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
