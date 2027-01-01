# Dependencies

Every other package that reaches your machine with leafmark 0.1.1: all levels, what pip installs and
what is compiled into the wheel, 64-bit Linux. Both counted in the same way on 1 January 2027:

| | packages besides itself |
|---|---:|
| leafmark 0.1.1 | 36 |
| pymupdf4llm 2.3 | 11 or more |

Measured for the Python packages. leafmark's wheel installs nothing else, and holds 36 crates. pymupdf4llm installs 11
packages; some of them hold compiled libraries, and how many is not published, so 11 is a lower bound and the two
numbers do not show which of the two has fewer.

| Package | What it does here | Contains | Published by |
|---|---|---|---|
| `adler2` 2.0.1 | Checksum of compressed streams | neither | oyvindln |
| `aes` 0.8.4 | Decrypts documents protected with AES | `unsafe` | Artyom Pavlov |
| `block-buffer` 0.10.4 | Buffering in sha2 | `unsafe` | Artyom Pavlov |
| `bytemuck` 1.25.2 | Typed views of bytes in read-fonts | `unsafe` | Lokathor |
| `cfg-if` 1.0.5 | Conditional compilation in aes and sha2 | neither | The Rust project |
| `cipher` 0.4.4 | Traits of aes | `unsafe` | Artyom Pavlov |
| `core_maths` 0.1.1 | The same, for read-fonts | neither | Manish Goregaokar, Robert Bastian |
| `cpufeatures` 0.2.17 | Finds the processor instructions for aes and sha2 | `unsafe` | Tony Arcieri |
| `crossbeam-deque` 0.8.8 | rayon's work queues | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `crossbeam-epoch` 0.9.21 | Memory reclamation for those queues | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `crossbeam-utils` 0.8.23 | Helpers for both | `unsafe`, build script | Jeehoon Kang, Amanieu d'Antras, Taiki Endo |
| `crypto-common` 0.1.7 | Traits of aes and sha2 | neither | Artyom Pavlov |
| `digest` 0.10.7 | Traits of sha2 | neither | Artyom Pavlov |
| `either` 1.19.0 | Part of rayon | `unsafe` | bluss, Josh Stone, Jack Wrenn |
| `foldhash` 0.2.0 | Hashing in read-fonts | `unsafe` | Orson Peters |
| `font-types` 0.12.7 | Number types of read-fonts | `unsafe` | Peter Burns, Will, Colin Rofls |
| `generic-array` 0.14.7 | Arrays in aes and sha2 | `unsafe`, build script | Bartłomiej Kamiński, Nova |
| `hayro-syntax` 0.10.0 | Reads the PDF file structure | `unsafe` | Laurenz Stampfl |
| `inout` 0.1.4 | Buffers of aes | `unsafe` | Artyom Pavlov |
| `libc` 0.2.192 | Names of C types and functions for the Python binding | `unsafe`, build script | The Rust project |
| `libm` 0.2.16 | Floating-point functions without the standard library | `unsafe`, build script | The Rust project |
| `memchr` 2.8.4 | Finds the trailer of a damaged file | `unsafe` | Andrew Gallant |
| `miniz_oxide` 0.8.9 | Decompresses streams | neither | oyvindln, Frommi |
| `once_cell` 1.21.4 | Values set once, inside the Python binding | `unsafe` | Alex Kladov, Michal 'vorner' Vaner |
| `pyo3-ffi` 0.30.1 | Python's C interface, declared for Rust | `unsafe`, build script | David Hewitt |
| `pyo3` 0.30.1 | The binding between Rust and Python | `unsafe`, build script | David Hewitt, Nikolay Kim |
| `rayon-core` 1.13.0 | rayon's thread pool | `unsafe`, build script | Josh Stone, Niko Matsakis |
| `rayon` 1.12.0 | Runs independent pieces of work on several threads | `unsafe` | Josh Stone, Niko Matsakis |
| `read-fonts` 0.47.0 | Reads embedded fonts | neither | Peter Burns, Will, Colin Rofls |
| `rustc-hash` 2.1.5 | Hashing in hayro-syntax | neither | The Rust project |
| `sha2` 0.10.9 | Key derivation for protected documents | `unsafe` | Tony Arcieri, Artyom Pavlov |
| `smallvec` 1.16.7 | Short lists in hayro-syntax and read-fonts | `unsafe` | Simon Sapin, Ms2ger, alejandro-vaz |
| `stable_deref_trait` 1.2.1 | Part of yoke | `unsafe` | Marvin Löbel, jpernst, Robert Grosse |
| `typenum` 1.20.1 | Numbers as types for generic-array | neither | Paho Lurie-Gregg |
| `yoke` 0.8.4 | Borrowed data held with its owner, in read-fonts | `unsafe` | Manish Goregaokar |
| `zerofrom` 0.1.8 | Part of yoke | neither | Manish Goregaokar |

An exact pin (`leafmark==0.1.1`) means that no later version reaches you before you choose it. The wheel already holds
the crates above, so nothing else is fetched.
