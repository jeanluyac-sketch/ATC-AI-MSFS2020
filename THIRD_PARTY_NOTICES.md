# Avisos de terceiros

Este arquivo lista o que o projeto usa de outras pessoas e em que condições. Conferido em 2026-12-25. Não é um parecer jurídico. A licença do próprio projeto continua indefinida: `LICENSE-STATUS.md`.

## Resumo do que pede atenção

| Componente | Condição | Situação |
|---|---|---|
| Reconhecedor de português (FastConformer PT) | **CC BY-NC 4.0: uso comercial proibido** | Baixado pelo usuário; fora do pacote e do repositório. Aguarda decisão do proprietário |
| Slint (janela) | Três licenças à escolha: GPL-3.0, paga ou gratuita com selo | Usamos a **gratuita com selo**; a GPL não é usada |
| Supertonic 2 (fala) | OpenRAIL: licença de modelo com restrições de uso | Baixado pelo usuário; fora do pacote. O texto das restrições precisa ser lido pelo proprietário |
| SimConnect.dll (Microsoft) | Não pode ser distribuída aqui | Fora do repositório e do pacote; o usuário a obtém no SDK |

Nenhuma biblioteca Rust ligada aos programas obriga a usar licença copyleft (GPL, LGPL, AGPL ou MPL). A Slint oferece a GPL só como uma das opções.

## Janela: Slint 1.19.1

- Autor: SixtyFPS GmbH. Origem: https://github.com/slint-ui/slint
- Licença escolhida (ADR-0024): **Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0**. O texto vem no pacote de distribuição, em `LICENCAS-DEPENDENCIAS.txt`.
- Condição cumprida: o selo da Slint (componente `AboutSlint`) aparece na tela **Sobre**, aberta pelo botão da barra principal. **Não remova esse selo.**
- Limites: só como parte de um aplicativo; não vale para sistemas embarcados; o aplicativo não pode expor a API da Slint.

## Voz: arquivos baixados pelo usuário

Nada disto está no repositório nem no pacote. O comando `atc-voice --fetch`, ou o botão da janela, baixa os arquivos dos lançamentos oficiais de https://github.com/k2-fsa/sherpa-onnx, confere o SHA-256 e grava estes créditos em `CREDITOS.txt`.

| Componente | Autor | Para quê | Licença |
|---|---|---|---|
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.4 | projeto k2-fsa | biblioteca de voz | Apache-2.0 |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Microsoft | executa os modelos; vem junto da sherpa-onnx | MIT |
| [Supertonic 2](https://huggingface.co/Supertone/supertonic-2) | Supertone Inc. | falar, inglês e português | OpenRAIL (modelo), MIT (código) |
| [Parakeet TDT 110M](https://huggingface.co/nvidia/parakeet-tdt_ctc-110m) | NVIDIA | entender inglês | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| [STT PT FastConformer Hybrid Large PC](https://huggingface.co/nvidia/stt_pt_fastconformer_hybrid_large_pc) | NVIDIA | entender português | [CC BY-NC 4.0](https://creativecommons.org/licenses/by-nc/4.0/), **não comercial** |

Os três modelos foram convertidos para o formato ONNX int8 pelo projeto sherpa-onnx.

## SimConnect (Microsoft)

O programa carrega a `SimConnect.dll` que o usuário indicar. O arquivo pertence à Microsoft, segue o contrato do SDK do MSFS 2020 e não é distribuído aqui. A `tests/fake-simconnect` é uma imitação escrita para este projeto, sem código da Microsoft.

## Serviço opcional: API da Anthropic

Usada só se o usuário ligar a IA, com a chave dele e sob os termos que ele aceitou com a Anthropic. Nenhum código da Anthropic está incluído.

## Ponytail — `AGENTS.md`

O arquivo `AGENTS.md` na raiz deste repositório é uma **cópia literal, sem modificações**, do adaptador oficial da skill Ponytail para agentes que leem um arquivo de regras.

- Origem: https://github.com/DietrichGebert/ponytail (arquivo `AGENTS.md`)
- Commit de origem: `96608e078b2d5ea607c5c3b8b5a54d1c1fba6846` (branch `main`, 2026-10-29)
- Versão do plugin nesse commit (`.claude-plugin/plugin.json`): `5.3.3`
- SHA-256 do arquivo copiado: `B98B15E1D683EE205E124B52B8D330128593F4A87B545CF8185E2712CD1BB25F`
- Copiado em: 2026-11-16
- Licença: MIT

Isto é o adaptador *instruction-only*: não inclui os comandos (`/ponytail`, `/ponytail-review`, `/ponytail-audit`), os níveis persistentes nem os hooks do plugin. Não substitui a instalação oficial do plugin onde ela for possível.

### Licença (MIT)

```
MIT License

Copyright (c) 2026 DietrichGebert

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
SOFTWARE.
```

## Bibliotecas Rust

Lista tirada de `cargo metadata` e `cargo tree`, com as versões do `Cargo.lock`, para Windows de 64 bits. "A OR B" significa que quem usa escolhe uma das licenças. Os textos completos vão no pacote de distribuição, em `LICENCAS-DEPENDENCIAS.txt`, gerado por `tools/package.ps1`.

Licenças menos comuns, todas permissivas:

- **Unicode-3.0** (família `icu_*` e outras): manter o aviso de direitos autorais.
- **CDLA-Permissive-2.0** (`webpki-root-certs`): dados, não código; ao redistribuir, manter o texto da licença.
- **BSL-1.0** (`clipboard-win`, `error-code`), **ISC** (`libloading`), **Zlib** (`foldhash`, `slotmap`), **BSD-2-Clause** (`arrayref`) e **BSD-3-Clause** (`tiny-skia`, `tiny-skia-path`).

Os programas também incluem a biblioteca padrão do Rust (MIT OR Apache-2.0) e partes do MinGW-w64 e do GCC, que vêm com o compilador Rust para o alvo `x86_64-pc-windows-gnu`. **Não conferido:** os avisos que essas partes do MinGW-w64 e do GCC pedem na distribuição.

### Dentro dos programas

| Biblioteca | Versão | Licença |
|---|---|---|

| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| allocator-api2 | 0.2.22 | MIT OR Apache-2.0 |
| arboard | 3.7.0 | MIT OR Apache-2.0 |
| arrayref | 0.3.9 | BSD-2-Clause |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 |
| base64 | 0.23.1 | MIT OR Apache-2.0 |
| base64ct | 1.8.3 | Apache-2.0 OR MIT |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| byteorder-lite | 0.1.0 | Unlicense OR MIT |
| bytes | 1.12.2 | MIT |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| chrono | 0.4.46 | MIT OR Apache-2.0 |
| clipboard-win | 5.5.1 | BSL-1.0 |
| clru | 0.6.3 | MIT |
| color_quant | 1.1.0 | MIT |
| const-field-offset | 0.2.1 | MIT OR Apache-2.0 |
| cpal | 0.18.2 | Apache-2.0 |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| critical-section | 1.2.0 | MIT OR Apache-2.0 |
| crossbeam-channel | 0.5.17 | MIT OR Apache-2.0 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 |
| cursor-icon | 1.2.0 | MIT OR Apache-2.0 OR Zlib |
| dasp_sample | 0.11.0 | MIT OR Apache-2.0 |
| data-url | 0.3.2 | MIT OR Apache-2.0 |
| der | 0.8.3 | Apache-2.0 OR MIT |
| derive_more | 2.1.1 | MIT |
| dpi | 0.1.2 | Apache-2.0 AND MIT |
| either | 1.19.0 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| error-code | 3.4.0 | BSL-1.0 |
| euclid | 0.22.14 | MIT OR Apache-2.0 |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| field-offset | 0.3.7 | MIT OR Apache-2.0 |
| fixed_decimal | 0.7.3 | Unicode-3.0 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| float-cmp | 0.9.0 | MIT |
| foldhash | 0.2.0 | Zlib |
| font-types | 0.12.7 | MIT OR Apache-2.0 |
| fontdb | 0.24.0 | MIT |
| fontique | 0.12.0 | Apache-2.0 OR MIT |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 |
| gif | 0.14.2 | MIT OR Apache-2.0 |
| harfrust | 0.12.0 | MIT |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 |
| htmlparser | 0.2.1 | MIT OR Apache-2.0 |
| http | 1.6.0 | MIT OR Apache-2.0 |
| httparse | 1.10.1 | MIT OR Apache-2.0 |
| i-slint-backend-selector | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-backend-winit | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-common | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-core | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-renderer-software | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| icu_collections | 2.4.0 | Unicode-3.0 |
| icu_decimal | 2.4.0 | Unicode-3.0 |
| icu_decimal_data | 2.4.0 | Unicode-3.0 |
| icu_locale_core | 2.4.0 | Unicode-3.0 |
| icu_locale_fallback | 2.4.0 | Unicode-3.0 |
| icu_locale_fallback_data | 2.4.0 | Unicode-3.0 |
| icu_normalizer | 2.4.0 | Unicode-3.0 |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 |
| icu_properties | 2.4.0 | Unicode-3.0 |
| icu_properties_data | 2.4.0 | Unicode-3.0 |
| icu_provider | 2.4.0 | Unicode-3.0 |
| icu_segmenter | 2.4.0 | Unicode-3.0 |
| icu_segmenter_data | 2.4.0 | Unicode-3.0 |
| idna | 1.1.0 | MIT OR Apache-2.0 |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT |
| image | 0.25.10 | MIT OR Apache-2.0 |
| image-webp | 0.2.5 | MIT OR Apache-2.0 |
| imagesize | 0.15.0 | MIT |
| imgref | 1.12.3 | CC0-1.0 OR Apache-2.0 |
| itertools | 0.15.0 | MIT OR Apache-2.0 |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| keyboard-types | 0.8.3 | MIT OR Apache-2.0 |
| kurbo | 0.13.2 | Apache-2.0 OR MIT |
| libloading | 0.9.1 | ISC |
| libm | 0.2.16 | MIT |
| linebender_resource_handle | 0.1.1 | Apache-2.0 OR MIT |
| litemap | 0.8.3 | Unicode-3.0 |
| log | 0.4.35 | MIT OR Apache-2.0 |
| lyon_algorithms | 1.0.22 | MIT OR Apache-2.0 |
| lyon_extra | 1.1.0 | MIT OR Apache-2.0 |
| lyon_geom | 1.0.20 | MIT OR Apache-2.0 |
| lyon_path | 1.0.19 | MIT OR Apache-2.0 |
| memchr | 2.8.4 | Unlicense OR MIT |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 |
| memoffset | 0.9.1 | MIT |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| moxcms | 0.8.2 | BSD-3-Clause OR Apache-2.0 |
| muda | 0.21.2 | Apache-2.0 OR MIT |
| native-tls | 0.2.18 | MIT OR Apache-2.0 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| parlance | 0.1.2 | Apache-2.0 OR MIT |
| parley | 0.12.0 | Apache-2.0 OR MIT |
| parley_data | 0.12.0 | Apache-2.0 OR MIT |
| parley_emoji | 0.12.0 | MIT |
| parley_engine | 0.12.0 | Apache-2.0 OR MIT |
| pem-rfc7468 | 1.0.0 | Apache-2.0 OR MIT |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 |
| pico-args | 0.5.0 | MIT |
| pin-project | 1.2.0 | Apache-2.0 OR MIT |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT |
| pin-weak | 1.1.0 | MIT |
| png | 0.18.1 | MIT OR Apache-2.0 |
| polycool | 0.4.0 | MIT OR Apache-2.0 |
| portable-atomic | 1.15.0 | Apache-2.0 OR MIT |
| potential_utf | 0.1.6 | Unicode-3.0 |
| pulldown-cmark | 0.13.6 | MIT |
| pxfm | 0.2.3 | BSD-3-Clause OR Apache-2.0 |
| quick-error | 2.0.1 | MIT/Apache-2.0 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| read-fonts | 0.41.0 | MIT OR Apache-2.0 |
| read-fonts | 0.47.0 | MIT OR Apache-2.0 |
| resvg | 0.49.0 | Apache-2.0 OR MIT |
| rgb | 0.8.53 | MIT |
| roxmltree | 0.21.3 | MIT OR Apache-2.0 |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |
| schannel | 0.1.31 | MIT |
| scoped-tls-hkt | 0.1.5 | MIT/Apache-2.0 |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| simplecss | 0.2.2 | Apache-2.0 OR MIT |
| siphasher | 1.0.6 | MIT OR Apache-2.0 |
| skrifa | 0.44.0 | MIT OR Apache-2.0 |
| skrifa | 0.50.0 | MIT OR Apache-2.0 |
| slab | 0.4.12 | MIT |
| slint | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| slotmap | 1.1.1 | Zlib |
| smallvec | 1.16.7 | MIT OR Apache-2.0 |
| smol_str | 0.2.2 | MIT OR Apache-2.0 |
| softbuffer | 0.4.8 | MIT OR Apache-2.0 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 |
| strict-num | 0.1.1 | MIT |
| strum | 0.28.0 | MIT |
| svgtypes | 0.16.2 | Apache-2.0 OR MIT |
| swash | 0.2.11 | Apache-2.0 OR MIT |
| sys-locale | 0.3.2 | MIT OR Apache-2.0 |
| taffy | 0.15.1 | MIT |
| thiserror | 2.0.24 | MIT OR Apache-2.0 |
| tiny-skia | 0.12.0 | BSD-3-Clause |
| tiny-skia-path | 0.12.0 | BSD-3-Clause |
| tinystr | 0.8.5 | Unicode-3.0 |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| tracing | 0.1.45 | MIT |
| tracing-core | 0.1.37 | MIT |
| unicase | 2.10.0 | MIT OR Apache-2.0 |
| unicode-bidi | 0.3.18 | MIT OR Apache-2.0 |
| unicode-linebreak | 0.1.5 | Apache-2.0 |
| unicode-script | 0.5.9 | MIT OR Apache-2.0 |
| unicode-segmentation | 1.14.0 | MIT OR Apache-2.0 |
| unicode-vo | 0.1.0 | MIT/Apache-2.0 |
| ureq | 3.6.0 | MIT OR Apache-2.0 |
| ureq-proto | 0.7.2 | MIT OR Apache-2.0 |
| url | 2.5.9 | MIT OR Apache-2.0 |
| usvg | 0.49.0 | Apache-2.0 OR MIT |
| utf8-zero | 0.8.1 | MIT OR Apache-2.0 |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT |
| utf_types | 1.0.0 | Apache-2.0 OR MIT |
| vtable | 0.5.1 | MIT OR Apache-2.0 |
| webbrowser | 1.2.8 | MIT OR Apache-2.0 |
| webpki-root-certs | 1.0.12 | CDLA-Permissive-2.0 |
| weezl | 0.1.12 | MIT OR Apache-2.0 |
| windows | 0.62.2 | MIT OR Apache-2.0 |
| windows-collections | 0.3.2 | MIT OR Apache-2.0 |
| windows-core | 0.62.2 | MIT OR Apache-2.0 |
| windows-future | 0.3.2 | MIT OR Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-numerics | 0.3.1 | MIT OR Apache-2.0 |
| windows-result | 0.4.1 | MIT OR Apache-2.0 |
| windows-strings | 0.5.1 | MIT OR Apache-2.0 |
| windows-sys | 0.52.0 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| windows-targets | 0.52.6 | MIT OR Apache-2.0 |
| windows-threading | 0.2.1 | MIT OR Apache-2.0 |
| windows_x86_64_gnu | 0.52.6 | MIT OR Apache-2.0 |
| winit | 0.30.13 | Apache-2.0 |
| writeable | 0.6.4 | Unicode-3.0 |
| xmlwriter | 0.1.0 | MIT |
| yazi | 0.2.2 | Apache-2.0 OR MIT |
| yoke | 0.8.4 | Unicode-3.0 |
| zeno | 0.3.3 | Apache-2.0 OR MIT |
| zerofrom | 0.1.8 | Unicode-3.0 |
| zeroize | 1.9.2 | Apache-2.0 OR MIT |
| zerotrie | 0.2.5 | Unicode-3.0 |
| zerovec | 0.11.9 | Unicode-3.0 |
| zmij | 1.0.23 | MIT |
| zune-core | 0.5.6 | MIT OR Apache-2.0 OR Zlib |
| zune-jpeg | 0.5.19 | MIT OR Apache-2.0 OR Zlib |

### Só para compilar

Rodam durante a compilação e não entram nos programas como biblioteca. A `png`, listada acima, também é usada no exemplo que gera imagens da janela.

| Biblioteca | Versão | Licença |
|---|---|---|
| annotate-snippets | 0.12.18 | MIT OR Apache-2.0 |
| anstyle | 1.0.15 | MIT OR Apache-2.0 |
| autocfg | 1.5.2 | Apache-2.0 OR MIT |
| by_address | 1.2.1 | MIT OR Apache-2.0 |
| bytemuck_derive | 1.12.1 | Zlib OR Apache-2.0 OR MIT |
| cfg_aliases | 0.2.2 | MIT |
| const-field-offset-macro | 0.2.1 | MIT OR Apache-2.0 |
| convert_case | 0.10.0 | MIT |
| countme | 3.0.1 | MIT OR Apache-2.0 |
| derive_more-impl | 2.1.1 | MIT |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 |
| hashbrown | 0.14.5 | MIT OR Apache-2.0 |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| i-slint-compiler | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| i-slint-core-macros | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| indexmap | 2.15.0 | Apache-2.0 OR MIT |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 |
| natord | 1.0.9 | MIT |
| num_enum | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| num_enum_derive | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| pin-project-internal | 1.2.0 | Apache-2.0 OR MIT |
| pin-utils | 0.1.1 | MIT OR Apache-2.0 |
| proc-macro-crate | 3.5.0 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| rowan | 0.17.0 | MIT OR Apache-2.0 |
| rspolib | 0.1.2 | MIT |
| rustc-hash | 1.1.0 | Apache-2.0/MIT |
| rustc_version | 0.4.1 | MIT OR Apache-2.0 |
| rustversion | 1.0.23 | MIT OR Apache-2.0 |
| semver | 1.0.28 | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 |
| slint-build | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| slint-macros | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 |
| smol_str | 0.3.7 | MIT OR Apache-2.0 |
| snafu | 0.8.9 | MIT OR Apache-2.0 |
| snafu-derive | 0.8.9 | MIT OR Apache-2.0 |
| spin_on | 0.1.1 | Apache-2.0 OR MIT |
| strum_macros | 0.28.0 | MIT |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| synstructure | 0.14.0 | MIT |
| text-size | 1.1.1 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.24 | MIT OR Apache-2.0 |
| toml_datetime | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_edit | 0.25.22+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| typed-index-collections | 3.5.0 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 |
| unicode-xid | 0.2.6 | MIT OR Apache-2.0 |
| version_check | 0.9.5 | MIT/Apache-2.0 |
| vtable-macro | 0.5.1 | MIT OR Apache-2.0 |
| windows-implement | 0.60.2 | MIT OR Apache-2.0 |
| windows-interface | 0.59.3 | MIT OR Apache-2.0 |
| winnow | 1.0.5 | MIT |
| yoke-derive | 0.8.4 | Unicode-3.0 |
| zerofrom-derive | 0.1.8 | Unicode-3.0 |
| zerovec-derive | 0.11.7 | Unicode-3.0 |
