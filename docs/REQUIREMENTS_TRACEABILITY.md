# Rastreabilidade de requisitos

**Estado em 2026-12-25.** Os 577 requisitos das seções 2 a 18 do master prompt estão catalogados em `docs/architecture/01_PRODUCT_REQUIREMENTS.md` e mapeados na matriz no fim deste documento, que é a da Fase 0 (o plano). O que a v0.1 cobre de fato está em "Cobertura na v0.1": 357 atendidos, 71 parciais e 149 não atendidos. Nenhum foi conferido no MSFS real. Nenhum requisito do master prompt foi descartado.

## Esquema de identificadores

Formato `PREFIXO-NNN`, numeração sequencial por prefixo, nunca reutilizada. Os seis primeiros prefixos vêm do master prompt (seção 20.3); os demais são propostos aqui para cobrir as outras seções e podem ser ajustados na Fase 0.

| Prefixo | Abrange | Origem |
|---|---|---|
| `FR` | Requisitos funcionais gerais do produto | Master prompt |
| `NFR` | Requisitos não funcionais (desempenho, confiabilidade, manutenção) | Master prompt |
| `SIM` | Integração SimConnect, dados da aeronave, rádios | Master prompt |
| `DATA` | Dados do simulador: extração, banco, rastreabilidade | Master prompt |
| `ATC` | Controladores, handoff, fraseologia, motor operacional | Master prompt |
| `AI` | Agentes ATC/PM, provedores, regras de saída | Master prompt |
| `TAXI` | Grafo de taxiways, roteamento, monitoramento de táxi | Proposto |
| `PM` | Copiloto (Pilot Monitoring) e níveis de autonomia | Proposto |
| `AUD` | STT, TTS, PTT/VAD, efeitos de rádio | Proposto |
| `TRF` | Tráfego nativo e injeção de tráfego externo | Proposto |
| `CHT` | Cartas externas opcionais | Proposto |
| `UI` | Interface Windows | Proposto |
| `SEC` | Segurança, permissões, credenciais, auditoria | Proposto |

## Mapa por seção do master prompt

Fases conforme a sequência de referência do master prompt (seção 19.4); a sequência definitiva é decisão pendente.

| Seção do master prompt | Prefixos | Documento previsto | Fase(s) de implementação |
|---|---|---|---|
| 2. Visão geral e contexto de uso | FR, NFR | 00, 01 | Todas |
| 3.1–3.2 SimConnect e dados da aeronave | SIM | 03 | 1 |
| 3.3 Rádios e frequências | SIM, ATC | 03, 06 | 1, 3 |
| 3.4 Instalações aeroportuárias | SIM, DATA | 03, 04, 07 | 2, 4 |
| 3.5 e 6.3 Exportação e inventário (texto quase idêntico nas duas seções; 6.3 acrescenta a reexportação) | DATA | 04 | 2 |
| 4.1 Controladores | ATC | 05 | 3, 5 |
| 4.2 Transferência entre controladores | ATC | 05, 06 | 3, 5 |
| 4.3 Fraseologia | ATC, AI | 05, 08 | 3, 5 |
| 5. Táxi e navegação no solo | TAXI | 07 | 4 |
| 6.1–6.2 Fonte única de verdade; não complementação | DATA | 04, 13 | 2, 6 |
| 6.4 Cartas externas opcionais | CHT | 11 | 6 |
| 6.5 Integridade e rastreabilidade do banco | DATA | 04, 13 | 2, 6 |
| 7.1 ATC AI | AI | 08 | 3, 5 |
| 7.2 PM AI | PM | 08 | 7 |
| 7.3 Comunicação entre agentes | AI, PM | 08 | 3, 7 |
| 8. Assinaturas, APIs e modelos locais | AI | 09 | 3 (primeiro provedor), 9 |
| 9. STT | AUD | 10 | 3 |
| 10. TTS e efeitos de rádio | AUD | 10 | 3, 9 |
| 11. Regras de saída da IA | AI, ATC | 08, 15 | 3 |
| 12. Tráfego | TRF | 12 | 8 |
| 13. Controle operacional e realismo | ATC, NFR | 05, 15 | 3, 5 |
| 14. Interface | UI | 14 | 1, depois incremental |
| 15. Banco de dados e persistência | DATA | 13 | 2 |
| 16. Segurança e confiabilidade | SEC, NFR | 15 | Todas |
| 17. Desempenho | NFR | 02, 16 | Todas; 9 |
| 18. Arquitetura modular | NFR | 02 | 0 |
| 19. Implementação e orquestração | — (processo) | 17, 18 | 0 |
| 20. Documentação a produzir | — (processo) | 00 | 0 |
| 21. Pesquisa obrigatória | — (processo) | `docs/research/` | 0 |
| 22. Análise crítica e decisões | — (processo) | 19, 20 | 0 |
| 23. Perguntas a responder | — (verificação final da Fase 0) | 00 | 0 |

Os números de documento referem-se ao índice em `docs/00_MASTER_PROJECT.md`.

## Cobertura na v0.1 (2026-12-25)

Requisito → módulo → teste, por faixa de IDs. Todo ID aparece uma vez. Módulos são pastas de `src/`; os testes são arquivos ou nomes de funções de teste.

- **Atendido**: há código e teste automático, na demonstração ou com dublês. **Não** quer dizer conferido no MSFS 2020 real: nenhum requisito foi.
- **Parcial**: atende parte do enunciado, ou falta teste; a coluna final diz o quê.
- **Não atendido**: não há código para isso na v0.1.

### Produto (FR) e qualidade (NFR)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| FR-001 a 005 | `sim`, `airport`, `app` | `link.rs`, `airport/tests/directory.rs` | Atendido | falta o MSFS real (R-11) |
| FR-006, 007 | `engine` | `flight.rs`, `scenarios.rs` | Atendido | |
| FR-008 | `airport`, `engine` | `a_clearance_names_only_procedures_in_the_data` | Atendido | |
| FR-009 | — | — | Não atendido | cartas são da Fase 6; hoje não há nenhuma |
| FR-010 | `voice`, `app` | `speech_goes_in_and_out_through_the_voice` | Atendido | voz humana não testada (R-15) |
| FR-011 | `engine` (`pm`) | `each_copilot_level_does_only_what_it_may` | Parcial | sem checklists nem briefing |
| FR-012 | — | — | Não atendido | injeção de tráfego: Fase 8 |
| FR-013 | `app` (`ai`) | `ai/tests.rs` | Parcial | só chave própria da Anthropic |
| FR-014 | todos | `flight.rs` | Atendido | funciona sem IA nem internet |
| NFR-001, 002 | todos | revisão | Atendido | |
| NFR-003, 004 | `sim`, `airport` | `link.rs`, `model.rs` | Atendido | |
| NFR-005 a 013 | `engine`, `contracts`, `app` | `scenarios.rs`, `guard.rs`, `store.rs` | Atendido | núcleo de passos e eventos, sem barramento |
| NFR-014, 022 | `sim`, `app` | `waits_for_the_simulator_and_reconnects`, `the_flight_survives_a_lost_connection` | Atendido | |
| NFR-015, 016 | `app` (`ai`) | `three_failures_pause_the_ai`, `a_bad_ai_never_changes_the_flight` | Atendido | |
| NFR-017, 018 | `app`, `voice` | `a_voice_that_dies_leaves_the_flight_in_text` | Atendido | |
| NFR-019 | `airport`, `engine` | `an_unknown_frequency_is_silent_with_a_warning` | Atendido | |
| NFR-020, 021, 023, 024 | `engine`, `sim` | `a_jump_drops_every_clearance`, `pause_menu_and_flight_changes` | Atendido | |
| NFR-025 | `airport` | `damaged_airports_never_panic` | Atendido | |
| NFR-026 | — | — | Não atendido | não detecta pacotes alterados |
| NFR-027, 028, 038 | todos | `memory.rs` | Parcial | o app completo ainda não foi medido |
| NFR-029, 030, 034 a 037 | `sim`, `app` | `position_rate_follows_the_phase_and_pause_is_reported`, `timing_of_one_poll` | Parcial | latência real não medida |
| NFR-031 | `app` (`ai`) | `request_has_the_agreed_shape` | Parcial | há limite por resposta, sem contagem de uso |
| NFR-032, 033 | `voice` | `selftest.rs` (pede vozes) | Parcial | medido só na máquina de desenvolvimento |
| NFR-039 a 041 | workspace | o Cargo recusa ciclos | Atendido | |
| NFR-042 | `sim` | `version_mismatch_and_msfs_2024_stop_for_good` | Atendido | |

### Simulador (SIM) e dados (DATA)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| SIM-001 a 003 | `sim` | `link.rs`, `sim/tests/acceptance.rs` | Atendido | só com a DLL falsa |
| SIM-004 a 007, 009 a 012 | `sim` | `aircraft_radios_list_and_traffic` | Atendido | |
| SIM-008 (TAS), 013, 014, 016, 017 | — | — | Não atendido | TAS, atitude, superfícies, trem e flaps não são lidos |
| SIM-015, 018 | `sim` | `aircraft_radios_list_and_traffic` | Parcial | só motor 1 ligado e peso total |
| SIM-019 a 022 | `sim` | `flight_plan_from_the_simulator`, `models` | Atendido | |
| SIM-023, 024 | `airport`, `sim` | `location_on_the_surface` | Atendido | |
| SIM-025, 027 a 031, 034 a 036, 038, 039 | `sim`, `airport` | `link.rs`, `frequencies_in_any_unit` | Atendido | 8,33 kHz não conferido (R-13) |
| SIM-026 | `sim` | `a_refused_variable_is_replaced_and_explained_once` | Atendido | |
| SIM-032, 033 | `airport` | `radio_off_range_limits_and_band` | Parcial | distância calculada pelo app, não lida dessas variáveis |
| SIM-037 | `sim` | `commands_map_to_the_catalogue` | Atendido | |
| SIM-040 a 051 | `sim`, `airport` | `whole_airport`, `taxi.rs` | Atendido | formato do Facilities não confirmado no real (R-11) |
| SIM-052 | `sim`, `engine` | `a_clearance_names_only_procedures_in_the_data` | Parcial | nome, pista e extremos; sem a trajetória |
| SIM-053 | `sim` | `whole_airport` | Parcial | torre e declinação; sem outras informações |
| DATA-001, 002, 017, 019, 020, 022 a 024, 027 a 030, 034, 035, 038 a 040 | `airport`, `sim`, `app` | `model.rs`, `whole_airport`, `incomplete_and_missing_airports` | Atendido | aeroportos lidos sob demanda |
| DATA-003 | `sim` | — | Parcial | recebe o que o simulador entrega; não sabe se veio de addon |
| DATA-025, 026 | `sim` | `a_repeated_list_packet_does_not_cut_the_list` | Parcial | lista em memória, sem base mundial |
| DATA-033 | `sim`, `engine` | `whole_airport` | Parcial | igual a SIM-052 |
| DATA-004 a 016, 018, 021, 031, 032, 036, 037 | — | — | Não atendido | extração e pacotes: Fase 2 |
| DATA-041 a 045 | `app` (`store`), `sim` | `from_the_demonstration_to_msfs_and_back` | Parcial | pastas por origem; não há fonte externa para isolar |
| DATA-046, 047 | `contracts` (`raw`) | `short_sections_are_incomplete_and_json_round_trips` | Atendido | versão e data em cada aeroporto gravado |
| DATA-048 a 050, 052 a 054, 064 | — | — | Não atendido | sem banco SQL nem pacotes (ADR-0022) |
| DATA-051 | `app` (`store`) | `corrupt_files_are_set_aside_with_a_warning` | Parcial | confere se o arquivo é legível, sem assinatura |
| DATA-055 | `sim` | `aircraft_radios_list_and_traffic` | Parcial | tráfego só em memória |
| DATA-056 a 063 | `app` (`store`) | `store.rs` | Parcial | sessão interrompida não é retomada ao reabrir |
| DATA-065 | repositório | revisão | Atendido | |

### Controladores (ATC)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| ATC-001 a 009 | `airport`, `engine` | `directory.rs`, `a_station_that_is_not_the_next_one_redirects_without_taking_over`, `roles_stay_within_their_work` | Atendido | |
| ATC-010 a 016 | `engine` | `flight.rs`, `ground_gives_the_clearance_where_there_is_no_clearance_position` | Atendido | |
| ATC-017 a 025 | `engine`, `airport` | `a_runway_is_crossed_only_after_its_own_clearance`, `taxi.rs` | Atendido | |
| ATC-026 a 028, 031 a 033 | `engine` | `engine/tests/acceptance.rs` | Atendido | |
| ATC-029 | `engine` | `a_vfr_circuit_leaves_and_lands_at_the_same_airport` | Atendido | |
| ATC-030, 114 | `engine` | `traffic_on_final_makes_the_departure_wait_or_line_up` | Parcial | protege a pista; sem separação entre aviões em voo |
| ATC-034, 035, 037, 039 | `engine` | `flight.rs` | Atendido | |
| ATC-036, 045 | `engine` | — | Não atendido | Departure e Center mandam direto ao ponto, sem proas |
| ATC-038 | `engine` | `a_clearance_names_only_procedures_in_the_data` | Parcial | a SID é citada, o voo por ela não é acompanhado |
| ATC-040, 041, 043, 044, 047 | `engine` | `a_centre_out_of_turn_sends_the_pilot_to_the_right_station` | Atendido | |
| ATC-042, 068, 111 | `airport` | `a_center_answers_only_in_its_sector` | Parcial | setor é regra do app, pela distância (ADR-0010) |
| ATC-046, 055 | — | — | Não atendido | separação e sequenciamento: Fase 8 |
| ATC-048 | `engine` | — | Parcial | a coordenação é implícita na transferência |
| ATC-049, 050, 052 a 054, 057 | `engine` | `without_an_approach_procedure_the_aircraft_is_vectored_to_final` | Atendido | sem sub-posições de Approach |
| ATC-051 | `phrase` | — | Não atendido | a frase existe, mas o motor nunca designa STAR |
| ATC-056 | `phrase` | — | Não atendido | a frase existe, mas o motor nunca dá velocidade |
| ATC-058, 061 | `engine` | revisão | Atendido | ADR-0013 |
| ATC-059, 060 | `engine` | `opened_during_the_landing_roll_the_aircraft_is_taxied_in` | Atendido | |
| ATC-062 a 067, 069 a 076 | `engine` | `staying_on_the_old_frequency_brings_a_reminder`, `flight.rs` | Atendido | |
| ATC-077, 078, 082 a 084, 086 a 088 | `phrase` | `phrase/tests/acceptance.rs`, `exact_wording` | Atendido | |
| ATC-079 a 081 | `phrase` | `exact_wording` | Parcial | FAA, DECEA e AIP não conferidos com os manuais (R-14) |
| ATC-085 | — | — | Não atendido | só inglês e português |
| ATC-089 a 092, 094, 095, 097 a 100 | `phrase`, `engine` | `every_request_is_understood`, `a_wrong_value_is_corrected_and_then_confirmed` | Atendido | |
| ATC-093 | `engine` | `an_altitude_bust_is_noticed_once_a_minute` | Atendido | |
| ATC-096 | `phrase`, `engine` | `every_request_in_every_phase_gets_a_safe_answer` | Parcial | o pedido é entendido; vetor só na aproximação |
| ATC-101 a 110, 112, 113, 115 | `engine` | `engine/tests/acceptance.rs` | Atendido | |

### Inteligência artificial (AI)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| AI-001, 002, 008 a 014, 069 | `engine`, `phrase` | `validator_rejects_improper_text`, `roles_stay_within_their_work` | Atendido | |
| AI-003, 005 a 007, 015 a 020 | `app` (`ai`, `session`) | `the_ai_rewords_within_the_rules`, `the_ai_chats_only_when_the_order_is_unknown` | Atendido | dois papéis no mesmo modelo, sem conversa entre eles |
| AI-004, 052 | — | — | Não atendido | um só modelo para os dois papéis |
| AI-021 a 026, 028 a 031 | — | — | Não atendido | assinaturas: ADR-0008, aguarda o proprietário |
| AI-027, 032, 060 a 062, 067 | `app` (`ai`) | `three_failures_pause_the_ai`, `deadline_covers_both_attempts` | Atendido | a contingência é a frase pronta, não outro provedor |
| AI-033, 034, 041, 043 | `app` (`ai`, `secrets`) | `ai/tests.rs`, `saves_replaces_loads_and_deletes` | Atendido | nenhuma chamada real (R-16) |
| AI-035 a 038, 053 a 058 | — | — | Não atendido | outros provedores e modelos locais: Fase 9 |
| AI-039, 040, 059 | `app` (`ai`) | troca do transporte nos testes | Parcial | há um ponto de troca, não um gerenciador |
| AI-042 | `contracts` (`Settings`) | `settings_fill_missing_fields` | Parcial | só editando `settings.json` |
| AI-044 a 051, 063 a 066 | — | — | Não atendido | limites fixos no código; sem telas, custo nem medição |
| AI-068 | `engine`, `app` | `flight.rs` | Atendido | |
| AI-070 a 077, 079 a 082 | `app` (`ai`), `phrase` | `validator_rejects`, `chat_check_blocks_unknown_numbers_and_clearances` | Atendido | |
| AI-078 | `app` (`ai`) | revisão | Parcial | contrato reduzido a opção e texto |

### Táxi (TAXI) e copiloto (PM)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| TAXI-001 a 019, 021 a 025, 027, 030 a 032 | `airport`, `engine` | `airport/tests/taxi.rs`, `airport/tests/acceptance.rs` | Atendido | sinais e eixos do grafo real não confirmados (Q-15) |
| TAXI-020 | `phrase` | `every_request_in_every_phase_gets_a_safe_answer` | Não atendido | o pedido é entendido, mas não há orientação passo a passo |
| TAXI-026 | `airport` | `weight_limit_closes_a_path` | Parcial | usa o peso; não compara a largura |
| TAXI-028 | `airport` | `calibration_finds_each_convention` | Parcial | nenhum cenário de terceiros testado |
| TAXI-029 | — | — | Não atendido | não há cartas |
| PM-001 a 005, 012 a 015, 017 a 024 | `engine` (`pm`), `app` | `the_pm_speaks_only_as_its_level_allows`, `orders_on_the_intercom_respect_the_level` | Atendido | conversa livre só com a IA |
| PM-009, 010 | `engine` (`pm`) | `an_altitude_bust_is_noticed_once_a_minute` | Parcial | avisa desvios de rota e altitude; não conduz a navegação nem a descida |
| PM-006, 008, 011 | — | — | Não atendido | não acompanha a configuração do avião nem conduz decolagem e pouso |
| PM-007, 016 | — | — | Não atendido | checklists e briefing: Fase 7 |
| PM-025, 027 a 031 | `contracts` (`guard`), `app` | `guard.rs`, `stop_silences_and_blocks_in_the_same_step` | Atendido | só rádios e transponder |
| PM-026 | — | — | Não atendido | nível 3 funciona como o 2 no MSFS |

### Som (AUD)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| AUD-001 a 007, 009, 010, 012, 018 a 021 | `app`, `voice` | `ptt.rs`, `speech_goes_in_and_out_through_the_voice` | Atendido | voz humana não testada; português em correção (R-15) |
| AUD-008, 022 | — | — | Não atendido | sem serviço de voz em nuvem |
| AUD-011, 013 a 016 | — | — | Não atendido | sem ajuste de sensibilidade, detecção de voz ou ruído |
| AUD-017 | `app` | — | Parcial | o texto ouvido aparece na conversa; não pede confirmação |
| AUD-023, 026, 027, 029, 032 | `voice`, `app` | `a_station_keeps_its_voice_and_stays_in_range` | Atendido | |
| AUD-024, 025, 028, 030, 031 | — | — | Não atendido | as vozes são sorteadas pela estação; não há escolha nem sotaque |
| AUD-033 a 038, 041, 045 a 047 | `app` (`audio/dsp`) | `dsp.rs` | Atendido | inteligibilidade não julgada por pessoas |
| AUD-039, 040, 042 a 044 | — | — | Não atendido | interferência, cortes e outros efeitos |

### Tráfego (TRF), cartas (CHT), janela (UI) e segurança (SEC)

| Requisitos | Módulo | Teste | Estado | Observação |
|---|---|---|---|---|
| TRF-002, 012 a 014 | `sim` | `aircraft_radios_list_and_traffic` | Atendido | |
| TRF-003 | `engine` | `random_pilots_are_never_cleared_onto_an_occupied_runway` | Parcial | só ocupação de pista e aviso de tráfego |
| TRF-001, 004 a 011, 015 a 034 | — | — | Não atendido | Fase 8 |
| CHT-001 a 013 | — | — | Não atendido | Fase 6; nenhuma carta existe no app |
| UI-001 a 013, 019, 020, 024, 025, 027 | `ui`, `app` | `ui/src`, `app/tests/session.rs` | Atendido | aparência conferida por imagens, não por teste |
| UI-014 | `ui` | — | Parcial | tráfego só como desenho no mapa |
| UI-016 | `ui` | `profile_needs_both_ends_of_the_plan` | Parcial | distância, rumo e perfil |
| UI-034 | `ui` | — | Parcial | falta o voo de avaliação feito por uma pessoa |
| UI-021 | `ui` | — | Parcial | existe; sem teste |
| UI-022, 026 | `ui` | — | Parcial | janela comum do Windows; sem recurso próprio |
| UI-023 | `app` (`ptt`) | `ptt.rs` | Parcial | só os dois botões de falar |
| UI-030 | `ui`, `app` | `the_key_is_never_shown_nor_written` | Atendido | |
| UI-031 | `app` (`store`) | `audit_and_flight_are_lines_and_audit_failure_is_reported` | Parcial | grava em arquivo; não há tela |
| UI-015, 017, 018, 028, 029, 032, 033 | — | — | Não atendido | |
| SEC-001 a 003 | todos | revisão | Atendido | |
| SEC-004 | `ui` | revisão | Atendido | aviso na abertura e em Sobre |
| SEC-005, 009 | `sim`, `contracts`, `voice` | `random_packets_with_a_fixed_seed`, `hostile_headers_and_json_are_errors` | Atendido | |
| SEC-006, 007 | `app` (`secrets`) | `refuses_bad_keys_without_repeating_them`, `api_key_never_reaches_debug_output` | Atendido | |
| SEC-008 | `app` | — | Parcial | só o registro de falhas e o relatório do simulador |
| SEC-010, 011 | `app` (`ai`), `phrase` | `validator_rejects_questions_and_strays`, `chat_check_blocks_unknown_numbers_and_clearances` | Atendido | |
| SEC-012 | `contracts`, `app` | `every_decision_is_audited` | Parcial | comandos ao avião; as decisões do motor ficam só na conversa |
| SEC-013 a 015 | `contracts` (`guard`), `app` | `rule_1_emergency_stop`, `without_an_audit_trail_no_command_goes_out` | Atendido | |

## Matriz de requisitos

Enunciados completos e critérios de aceitação estão em `docs/architecture/01_PRODUCT_REQUIREMENTS.md`, sob o mesmo ID. Total: 577 requisitos.

Legenda: **Documento(s)** pelo índice de `docs/00_MASTER_PROJECT.md`; **Frente** de pesquisa da Fase 0 (`docs/implementation/18_MULTI_AGENT_WORKPLAN.md`, seção 4), com "—" quando nenhuma frente cobre o assunto e a responsabilidade é do arquiteto-chefe; **Fase** pela sequência de referência (1–9 = transversal a todas as fases de implementação); **Teste**: U unitário, I integração com dublês, S cenário simulado/replay, M manual no simulador real, R revisão documental. Requisitos marcados `[investigar]` no catálogo são condicionais à pesquisa.

| ID | Título curto | Origem | Módulo(s) | Documento(s) | Frente | Fase | Teste |
|---|---|---|---|---|---|---|---|
| FR-001 | Aplicação independente em paralelo | 2, 3, 17 | SimConnect Bridge, User Interface | 01, 02 | R08 | 1 | M |
| FR-002 | Leitura contínua da aeronave | 2 | Aircraft State Monitor, SimConnect Bridge | 01, 03 | R01 | 1 | I, M |
| FR-003 | Aeroporto e espaço aéreo atuais | 2 | Airport Facilities Manager, ATC Engine, Simulator Database Manager | 01, 05 | R04 | 1, 5 | S, M |
| FR-004 | Frequências configuradas | 2 | Radio Frequency Manager, SimConnect Bridge | 01, 03 | R01 | 1 | I, M |
| FR-005 | Estação da frequência selecionada | 2, 3.3 | ATC Station Resolver, Simulator Database Manager | 01, 06 | R04 | 1, 3 | U, S |
| FR-006 | Múltiplos controladores | 2, 4 | ATC Engine, ATC Agent | 01, 05 | R04 | 3, 5 | S |
| FR-007 | Condução em todas as fases | 2 | ATC Engine, Flight Session Manager | 01, 05 | R04 | 5 | S, M |
| FR-008 | Fonte de verdade operacional | 2, 6 | Simulator Database Manager, ATC Engine | 01, 04 | R02 | 2 | R, I |
| FR-009 | Cartas somente opcionais | 2, 6.4 | Optional Charts Manager, Simulator Database Manager | 01, 11 | R11 | 6 | I |
| FR-010 | Comunicação por voz | 2, 9, 10 | STT Engine, TTS Engine | 01, 10 | R06 | 3 | I, M |
| FR-011 | Copiloto independente | 2, 7.2 | PM Agent | 01, 08 | R05 | 7 | I, M |
| FR-012 | Tráfego personalizado opcional | 2, 12 | Traffic Monitor, External Traffic Provider, AI Traffic Injector | 01, 12 | R07 | 8 | M |
| FR-013 | Modalidades de IA | 2, 8 | AI Provider Manager | 01, 09 | R05 | 3, 9 | I |
| FR-014 | Sem assinatura de produto comercial | 2 | Todos os módulos | 01 | R05 | 5 | R, M |
| NFR-001 | Uso pessoal e privado | 2, 8 | Todos os módulos | 00, 01 | R05 | 0 | R |
| NFR-002 | Sem elementos proprietários de referência | 2 | Todos os módulos | 00, 01 | R04 | 0 | R |
| NFR-003 | Execução fora do processo do simulador | 3.1 | SimConnect Bridge | 02, 03 | R01 | 0 | R |
| NFR-004 | Fidelidade acima da conveniência | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | R |
| NFR-005 | Máquinas de estados | 13 | ATC Engine, Flight Session Manager | 02, 05 | R04 | 3 | R, U |
| NFR-006 | Sistema de eventos | 13 | Todos os módulos | 02 | R04 | 3 | R, I |
| NFR-007 | Regras operacionais | 13 | ATC Engine | 05 | R04 | 3 | R, U |
| NFR-008 | Dados do simulador nas decisões | 13 | ATC Engine, Simulator Database Manager | 05 | R04 | 3 | U |
| NFR-009 | Modelos de linguagem subordinados | 13 | ATC Agent, PM Agent, AI Provider Manager, ATC Engine | 02, 08 | R05 | 3 | R, I |
| NFR-010 | Gerenciamento de sessões | 13 | Flight Session Manager | 05, 13 | R04 | 3 | I |
| NFR-011 | Validação de mensagens | 13 | ATC Engine, Logging and Diagnostics | 02, 15 | R10 | 3 | U |
| NFR-012 | Histórico de comunicação | 13 | Flight Session Manager, Logging and Diagnostics | 05, 13 | R04 | 3 | I |
| NFR-013 | Arquitetura orientada a eventos | 13 | Todos os módulos | 02 | R04 | 0 | R |
| NFR-014 | Perda de conexão SimConnect | 13 | SimConnect Bridge, Aircraft State Monitor, Flight Session Manager | 03, 15 | R10 | 1 | I, M |
| NFR-015 | Perda de internet | 13 | AI Provider Manager, External Traffic Provider, Optional Charts Manager | 09, 15 | R10 | 3 | I |
| NFR-016 | Falha do modelo de IA | 13 | AI Provider Manager, ATC Agent, PM Agent | 09, 15 | R10 | 3 | I |
| NFR-017 | Falha de STT | 13 | STT Engine | 10, 15 | R10 | 3 | I |
| NFR-018 | Falha de TTS | 13 | TTS Engine, User Interface | 10, 15 | R10 | 3 | I |
| NFR-019 | Frequência inválida | 13 | Radio Frequency Manager, ATC Station Resolver | 06, 15 | R10 | 3 | U, S |
| NFR-020 | Mudança inesperada de aeroporto | 13 | Airport Facilities Manager, ATC Engine, Flight Session Manager | 05, 15 | R10 | 3 | S |
| NFR-021 | Mudança de aeronave | 13 | Aircraft State Monitor, Flight Session Manager | 03, 15 | R10 | 3 | I, M |
| NFR-022 | Reinicialização do simulador | 13 | SimConnect Bridge, Flight Session Manager | 03, 15 | R10 | 3 | M |
| NFR-023 | Desvio da rota | 13 | ATC Engine, Flight Session Manager | 05, 15 | R10 | 5 | S |
| NFR-024 | Perda de sincronização | 13 | Aircraft State Monitor, Flight Session Manager, ATC Engine | 05, 15 | R10 | 3 | S |
| NFR-025 | Dados ausentes ou inconsistentes no cenário | 13 | Airport Facilities Manager, Taxiway Graph Engine, Simulator Database Manager | 07, 15 | R10 | 4 | U, S |
| NFR-026 | Pacotes alterados após exportação | 13 | Simulator Content Extractor, Simulator Database Manager | 04, 15 | R10 | 2 | I |
| NFR-027 | Consumo de CPU | 17 | Todos os módulos | 02, 16 | R10 | 1–9 | M |
| NFR-028 | Consumo de memória | 17 | Todos os módulos | 02, 16 | R10 | 1–9 | M |
| NFR-029 | Latência de SimConnect | 17 | SimConnect Bridge, Aircraft State Monitor | 03, 16 | R01 | 1 | M |
| NFR-030 | Requisições desnecessárias | 17 | SimConnect Bridge, AI Provider Manager, External Traffic Provider | 02, 16 | R01 | 1–9 | S |
| NFR-031 | Consumo de tokens | 17 | AI Provider Manager, ATC Agent, PM Agent | 09, 16 | R05 | 3, 9 | S |
| NFR-032 | Latência de STT | 17 | STT Engine | 10, 16 | R06 | 3, 9 | I |
| NFR-033 | Latência de TTS | 17 | TTS Engine, Radio Audio Processor | 10, 16 | R06 | 3, 9 | I |
| NFR-034 | Processamento redundante | 17 | Todos os módulos | 02, 16 | R10 | 1–9 | U |
| NFR-035 | Atualizações excessivas | 17 | Aircraft State Monitor, User Interface | 02, 16 | R08 | 1–9 | U |
| NFR-036 | Intervalos por tipo de tarefa | 17 | SimConnect Bridge, Aircraft State Monitor, Simulator Database Manager | 02, 03 | R01 | 1 | I |
| NFR-037 | Prioridades de processamento | 17 | Todos os módulos | 02, 16 | R10 | 1–9 | S |
| NFR-038 | Computadores com recursos limitados | 17 | Todos os módulos | 02, 16 | R05 | 9 | M |
| NFR-039 | Arquitetura modular | 18 | Todos os módulos | 02 | — | 0 | R |
| NFR-040 | Contratos entre módulos | 18 | Todos os módulos | 02 | — | 0 | R |
| NFR-041 | Sem dependências circulares | 18 | Todos os módulos | 02 | — | 0 | R, U |
| NFR-042 | MSFS 2020 como alvo | 21 | SimConnect Bridge, Simulator Content Extractor | 03, 04 | R01 | 0 | R |
| SIM-001 | SimConnect como mecanismo principal | 2, 3.1 | SimConnect Bridge | 03 | R01 | 1 | I, M |
| SIM-002 | Conexão persistente | 3.1 | SimConnect Bridge | 03 | R01 | 1 | M |
| SIM-003 | Monitoramento sem prejudicar o jogo | 3.1 | SimConnect Bridge, Aircraft State Monitor | 03, 16 | R01 | 1 | M |
| SIM-004 | Latitude e longitude | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-005 | Altitude indicada e verdadeira | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-006 | Altitude acima do solo | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-007 | IAS | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-008 | TAS | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-009 | Ground speed | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-010 | Heading magnético e verdadeiro | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-011 | Track | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-012 | Razão de subida e descida | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-013 | Pitch, roll e yaw | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-014 | Superfícies de controle | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-015 | Estado dos motores | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-016 | Trens de pouso | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-017 | Flaps | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-018 | Peso e parâmetros da aeronave | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-019 | Identificação da aeronave | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-020 | Matrícula e callsign | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-021 | Plano de voo ativo | 3.2 | SimConnect Bridge, Aircraft State Monitor, Flight Session Manager | 03 | R01 | 1 | I, M |
| SIM-022 | Origem e destino | 3.2 | SimConnect Bridge, Aircraft State Monitor, Flight Session Manager | 03 | R01 | 1 | I, M |
| SIM-023 | Posição relativa às instalações | 3.2 | Aircraft State Monitor, Airport Facilities Manager, Taxiway Graph Engine | 03, 07 | R03 | 1, 4 | U, S |
| SIM-024 | Solo ou voo | 3.2 | SimConnect Bridge, Aircraft State Monitor | 03 | R01 | 1 | I, M |
| SIM-025 | Estado dos sistemas de rádio | 3.2 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | I, M |
| SIM-026 | Descoberta de capacidades | 3.2 | Aircraft State Monitor, SimConnect Bridge | 03 | R01 | 1 | U, I |
| SIM-027 | Leitura dos rádios COM | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | I, M |
| SIM-028 | COM ACTIVE FREQUENCY | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | I, M |
| SIM-029 | COM STANDBY FREQUENCY | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | I, M |
| SIM-030 | COM ACTIVE FREQ IDENT | 3.3 | SimConnect Bridge, Radio Frequency Manager, ATC Station Resolver | 03, 06 | R01 | 1 | M |
| SIM-031 | COM ACTIVE FREQ TYPE | 3.3 | SimConnect Bridge, Radio Frequency Manager, ATC Station Resolver | 03, 06 | R01 | 1 | M |
| SIM-032 | COM ACTIVE DISTANCE | 3.3 | SimConnect Bridge, Radio Frequency Manager, ATC Station Resolver | 03, 06 | R01 | 1 | M |
| SIM-033 | COM ACTIVE BEARING | 3.3 | SimConnect Bridge, Radio Frequency Manager, ATC Station Resolver | 03, 06 | R01 | 1 | M |
| SIM-034 | COM RECEIVE | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | M |
| SIM-035 | COM TRANSMIT | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | M |
| SIM-036 | Seleção de COM1 ou COM2 | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | M |
| SIM-037 | Outros SimVars e eventos de rádio | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | R, M |
| SIM-038 | Detecção de troca no cockpit | 3.3 | SimConnect Bridge, Radio Frequency Manager | 03, 06 | R01 | 1 | M |
| SIM-039 | Ativa, espera, transmissor, apto a receber | 3.3 | Radio Frequency Manager | 06 | R01 | 1 | U |
| SIM-040 | Consulta de Facilities | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | I, M |
| SIM-041 | Aeroportos | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2 | M |
| SIM-042 | Pistas (runways) | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2 | M |
| SIM-043 | Cabeceiras | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2 | M |
| SIM-044 | Frequências do aeroporto | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 06 | R01 | 2 | M |
| SIM-045 | Pontos de táxi (TAXI_POINT) | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-046 | Caminhos de táxi (TAXI_PATH) | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-047 | Nomes das taxiways (TAXI_NAME) | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-048 | Pontos de espera | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-049 | Hold short | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-050 | Estacionamentos (TAXI_PARKING) | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-051 | Gates | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 07 | R01 | 2, 4 | M |
| SIM-052 | Aproximações e procedimentos | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03, 05 | R01 | 2, 5 | M |
| SIM-053 | Outras informações do cenário | 3.4 | SimConnect Bridge, Airport Facilities Manager | 03 | R01 | 2 | R, M |
| DATA-001 | Representação do aeroporto ativo | 3.4 | Airport Facilities Manager, Simulator Database Manager | 04, 07 | R02 | 2, 4 | S, M |
| DATA-002 | Sem aeroporto genérico da internet | 3.4 | Airport Facilities Manager, Simulator Database Manager | 04, 07 | R02 | 2 | R, I |
| DATA-003 | Aeroportos modificados por addons | 3.4 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-004 | Versões de cenários | 3.4 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | I |
| DATA-005 | Outras fontes internas | 3.4, 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | R |
| DATA-006 | Engenharia reversa de BGL | 3.4 | Simulator Content Extractor | 04 | R02 | 0 | R |
| DATA-007 | Ferramenta de preparação | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager, User Interface | 04, 13 | R02 | 2 | I, M |
| DATA-008 | Instalação e diretórios | 3.5, 6.3 | Simulator Content Extractor | 04 | R02 | 2 | I, M |
| DATA-009 | Pacotes instalados | 3.5, 6.3 | Simulator Content Extractor | 04 | R02 | 2 | I |
| DATA-010 | Cenários ativos e prioridade | 3.4, 3.5, 6.3 | Simulator Content Extractor | 04 | R02 | 2 | I, M |
| DATA-011 | Dados aeroportuários e de navegação | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-012 | Base normalizada | 3.5, 6.3 | Simulator Database Manager | 13 | R09 | 2 | R, U |
| DATA-013 | Origem de cada registro | 3.5, 6.3, 6.5, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U, I |
| DATA-014 | Detecção de alterações em pacotes | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | I |
| DATA-015 | Reconstrução ou atualização do banco | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | I |
| DATA-016 | Conflitos padrão × addon | 3.5, 6.3 | Simulator Content Extractor | 04 | R02 | 2 | I |
| DATA-017 | Dados indisponíveis ou incompletos | 3.4, 3.5, 6.3, 6.5 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U |
| DATA-018 | Reexportação e sincronização | 6.3, 6.5 | Simulator Content Extractor, Simulator Database Manager, User Interface | 04 | R02 | 2 | I, M |
| DATA-019 | Conteúdo instalado, não mundo real | 3.5, 6.3 | Simulator Database Manager | 04, 13 | R02 | 2 | R |
| DATA-020 | Addon ativo prevalece | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager, Airport Facilities Manager | 04 | R02 | 2 | S, M |
| DATA-021 | Confirmação pelo usuário | 3.5, 6.3 | Simulator Content Extractor, Simulator Database Manager, User Interface | 04, 14 | R02 | 2 | I, M |
| DATA-022 | Banco 100% do simulador | 6 | Simulator Database Manager | 04, 13 | R02 | 2, 6 | R, U |
| DATA-023 | Sem bases do mundo real | 6, 21 | Simulator Database Manager, ATC Engine | 04, 13 | R02 | 2, 6 | R |
| DATA-024 | Componentes operacionais usam só o banco do simulador | 6.1 | ATC Engine, Taxiway Graph Engine, ATC Station Resolver, Simulator Database Manager | 02, 04 | R02 | 2 | R |
| DATA-025 | Aeroportos presentes no MSFS | 6.1, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R02 | 2 | M |
| DATA-026 | Indicadores e identificadores | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-027 | Coordenadas e elevação | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-028 | Pistas e cabeceiras no banco | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-029 | Dimensões e orientações | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | M |
| DATA-030 | Frequências no banco | 6.1, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R02 | 2 | M |
| DATA-031 | Auxílios à navegação | 6.1, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R02 | 2, 6 | M |
| DATA-032 | Pontos de navegação e aerovias | 6.1, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R02 | 2, 6 | M |
| DATA-033 | SID, STAR e aproximações | 6.1, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R02 | 2, 6 | M |
| DATA-034 | Taxiways, taxi points e taxi paths | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04, 07 | R02 | 2, 4 | M |
| DATA-035 | Estacionamentos e gates no banco | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04, 07 | R02 | 2, 4 | M |
| DATA-036 | Dados de cenário e demais instalações | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2, 6 | R, M |
| DATA-037 | Outros elementos do MSFS | 6.1 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 6 | R |
| DATA-038 | Ausente no simulador é indisponível | 6.2 | Simulator Database Manager, ATC Engine, ATC Station Resolver | 04, 05 | R02 | 2 | U, S |
| DATA-039 | Sem busca automática na internet | 6.2 | Simulator Content Extractor, Simulator Database Manager | 04 | R02 | 2 | R, I |
| DATA-040 | Divergência: prevalece o simulador | 6.2 | Simulator Database Manager, ATC Engine | 04 | R02 | 2 | U |
| DATA-041 | Separação na arquitetura | 6.2, 16 | Simulator Database Manager, Optional Charts Manager, External Traffic Provider | 02, 11 | R09 | 0 | R |
| DATA-042 | Separação nos tipos de dados | 6.2, 16 | Simulator Database Manager, Optional Charts Manager | 13 | R09 | 2 | U |
| DATA-043 | Separação nas APIs internas | 6.2, 16 | Simulator Database Manager, Optional Charts Manager | 02, 13 | R09 | 2 | U, I |
| DATA-044 | Separação na interface | 6.2, 16 | User Interface, Optional Charts Manager | 11, 14 | R08 | 6 | M |
| DATA-045 | Separação no armazenamento | 15, 6.4, 16 | Simulator Database Manager, Optional Charts Manager | 13 | R09 | 2, 6 | U, I |
| DATA-046 | Versão do simulador da extração | 6.5, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U |
| DATA-047 | Data da última extração | 6.5, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U |
| DATA-048 | Pacotes analisados | 6.5 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U |
| DATA-049 | Metadados dos pacotes | 6.5, 15 | Simulator Content Extractor, Simulator Database Manager | 04, 13 | R09 | 2 | U |
| DATA-050 | Histórico de atualizações | 6.5 | Simulator Database Manager | 13 | R09 | 2 | U |
| DATA-051 | Verificação de integridade | 6.5, 16 | Simulator Database Manager | 13, 15 | R09 | 2 | U |
| DATA-052 | Aviso de banco desatualizado | 6.5, 16 | Simulator Content Extractor, Simulator Database Manager, User Interface | 04, 14 | R02 | 2 | I |
| DATA-053 | Banco local | 15 | Simulator Database Manager | 13 | R09 | 2 | I |
| DATA-054 | Metadados de cartas externas | 15 | Optional Charts Manager, Simulator Database Manager | 11, 13 | R11 | 6 | U |
| DATA-055 | Informações de tráfego | 15 | Traffic Monitor, External Traffic Provider, Simulator Database Manager | 12, 13 | R09 | 8 | U |
| DATA-056 | Preferências | 15 | Configuration Manager | 13 | R09 | 1 | I |
| DATA-057 | Configurações de IA | 15 | Configuration Manager, AI Provider Manager | 09, 13 | R09 | 3 | I |
| DATA-058 | Configurações de áudio | 15 | Configuration Manager | 10, 13 | R09 | 3 | I |
| DATA-059 | Histórico de voos | 15 | Flight Session Manager, Simulator Database Manager | 13 | R09 | 3 | I |
| DATA-060 | Sessões | 15 | Flight Session Manager, Simulator Database Manager | 13 | R09 | 3 | I |
| DATA-061 | Estados operacionais | 15 | Flight Session Manager, Simulator Database Manager | 13 | R09 | 3 | I |
| DATA-062 | Registros de erros | 15 | Logging and Diagnostics, Simulator Database Manager | 13, 15 | R09 | 1 | I |
| DATA-063 | Permanente × temporário | 15 | Simulator Database Manager, Flight Session Manager | 13 | R09 | 2 | U |
| DATA-064 | Migração do banco | 15 | Simulator Database Manager | 13 | R09 | 2 | U, I |
| DATA-065 | Dados licenciados | 15 | Simulator Database Manager, Optional Charts Manager, External Traffic Provider | 13 | R09 | 2, 6, 8 | R |
| ATC-001 | Comunicação dirigida ao controlador sintonizado | 3.3 | ATC Station Resolver, ATC Engine, Radio Frequency Manager | 06 | R04 | 3 | S |
| ATC-002 | Reconhecimento da nova frequência no handoff | 3.3, 4.2 | ATC Station Resolver, ATC Engine, Radio Frequency Manager | 06 | R04 | 3, 5 | S |
| ATC-003 | Sem frequência arbitrária | 3.3 | ATC Engine, ATC Agent, ATC Station Resolver | 06, 15 | R04 | 3 | U, S |
| ATC-004 | Associação baseada no simulador | 3.3 | ATC Station Resolver, Simulator Database Manager | 06 | R04 | 3 | U |
| ATC-005 | Frequências reutilizadas | 3.3 | ATC Station Resolver | 06 | R04 | 3 | U |
| ATC-006 | Critérios de resolução | 3.3 | ATC Station Resolver | 06 | R04 | 3 | U |
| ATC-007 | Incerteza na resolução | 3.3 | ATC Station Resolver, ATC Engine | 06 | R04 | 3 | U, S |
| ATC-008 | Estações com responsabilidades próprias | 4 | ATC Engine | 05 | R04 | 3, 5 | R, U |
| ATC-009 | Não um agente que troca de personalidade | 4 | ATC Engine, ATC Agent | 05, 08 | R04 | 0 | R |
| ATC-010 | Clearance Delivery | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 5 | S |
| ATC-011 | Clearance: autorização de rota | 4.1 | ATC Engine | 05 | R04 | 5 | U, S |
| ATC-012 | Clearance: SID | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-013 | Clearance: altitude inicial | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-014 | Clearance: código transponder | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-015 | Clearance: frequência de partida | 4.1 | ATC Engine, ATC Station Resolver | 05, 06 | R04 | 5 | U |
| ATC-016 | Clearance: instruções complementares | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-017 | Ground Control | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 3 | S |
| ATC-018 | Ground: pushback | 4.1 | ATC Engine | 05, 07 | R04 | 3, 4 | S |
| ATC-019 | Ground: táxi | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 3, 4 | S |
| ATC-020 | Ground: instruções de circulação | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | S |
| ATC-021 | Ground: identificação de taxiways | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | U |
| ATC-022 | Ground: hold short | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | U, S |
| ATC-023 | Ground: travessia de pistas | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | S |
| ATC-024 | Ground: pontos de espera | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | U |
| ATC-025 | Ground: estacionamento | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | U |
| ATC-026 | Tower Control | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 3 | S |
| ATC-027 | Tower: alinhamento | 4.1 | ATC Engine | 05 | R04 | 3 | U, S |
| ATC-028 | Tower: decolagem | 4.1 | ATC Engine | 05 | R04 | 3 | U, S |
| ATC-029 | Tower: circuito de tráfego | 4.1 | ATC Engine | 05 | R04 | 3 | S |
| ATC-030 | Tower: separação | 4.1 | ATC Engine, Traffic Monitor | 05 | R04 | 3, 8 | S |
| ATC-031 | Tower: pouso | 4.1 | ATC Engine | 05 | R04 | 3 | U, S |
| ATC-032 | Tower: arremetida | 4.1 | ATC Engine | 05 | R04 | 3 | S |
| ATC-033 | Tower: coordenação com Departure e Ground | 4.1 | ATC Engine | 05, 06 | R04 | 3, 5 | S |
| ATC-034 | Departure Control | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 5 | S |
| ATC-035 | Departure: decolagem e subida | 4.1 | ATC Engine | 05 | R04 | 5 | S |
| ATC-036 | Departure: vetoração | 4.1 | ATC Engine | 05 | R04 | 5 | U, S |
| ATC-037 | Departure: altitude autorizada | 4.1 | ATC Engine | 05 | R04 | 5 | S |
| ATC-038 | Departure: SID | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-039 | Departure: transferência ao controle de área | 4.1 | ATC Engine | 05, 06 | R04 | 5 | S |
| ATC-040 | Center / Area Control | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 5 | S |
| ATC-041 | Center: cruzeiro | 4.1 | ATC Engine | 05 | R04 | 5 | S |
| ATC-042 | Center: setores | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-043 | Center: instruções de altitude | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-044 | Center: mudanças de nível | 4.1 | ATC Engine | 05 | R04 | 5 | S |
| ATC-045 | Center: vetoração | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-046 | Center: separação | 4.1 | ATC Engine, Traffic Monitor | 05 | R04 | 5, 8 | S |
| ATC-047 | Center: transferências entre setores e centros | 4.1 | ATC Engine | 05, 06 | R04 | 5 | S |
| ATC-048 | Center: comunicação com outros controladores | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-049 | Approach Control | 4.1 | ATC Engine, ATC Agent | 05 | R04 | 5 | S |
| ATC-050 | Approach: descidas | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-051 | Approach: STAR | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-052 | Approach: vetoração radar | 4.1 | ATC Engine | 05 | R04 | 5 | S |
| ATC-053 | Approach: interceptação de procedimentos | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-054 | Approach: ILS, RNAV, VOR e outros | 4.1 | ATC Engine, Aircraft State Monitor | 05 | R04 | 5 | U |
| ATC-055 | Approach: sequenciamento | 4.1 | ATC Engine, Traffic Monitor | 05 | R04 | 5, 8 | S |
| ATC-056 | Approach: velocidade | 4.1 | ATC Engine | 05 | R04 | 5 | U |
| ATC-057 | Approach: transferência para Tower | 4.1 | ATC Engine | 05, 06 | R04 | 5 | S |
| ATC-058 | Arrival separado de Approach | 4.1 | ATC Engine | 05 | R04 | 0, 5 | R |
| ATC-059 | Transferência para Ground após o pouso | 4.1 | ATC Engine | 05, 06 | R04 | 5 | S |
| ATC-060 | Condução ao estacionamento final | 4.1 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4, 5 | S |
| ATC-061 | Outras estações relevantes | 4.1 | ATC Engine | 05 | R04 | 0, 5 | R |
| ATC-062 | Máquina de estados de responsabilidade | 4.2 | ATC Engine, Flight Session Manager | 05, 06 | R04 | 3, 5 | U |
| ATC-063 | Decisão por posição | 4.2 | ATC Engine | 05 | R04 | 5 | U |
| ATC-064 | Decisão por altitude | 4.2 | ATC Engine | 05 | R04 | 5 | U |
| ATC-065 | Decisão por fase do voo | 4.2 | ATC Engine, Flight Session Manager | 05 | R04 | 5 | U |
| ATC-066 | Decisão por aeroporto | 4.2 | ATC Engine | 05 | R04 | 5 | U |
| ATC-067 | Decisão por plano de voo | 4.2 | ATC Engine | 05 | R04 | 5 | U |
| ATC-068 | Decisão por espaço aéreo representado | 4.2 | ATC Engine, Simulator Database Manager | 05 | R04 | 5 | U |
| ATC-069 | Decisão por frequência selecionada | 4.2 | ATC Engine, Radio Frequency Manager | 05, 06 | R04 | 3, 5 | U |
| ATC-070 | Decisão por instruções de transferência | 4.2 | ATC Engine | 05, 06 | R04 | 5 | U |
| ATC-071 | Decisão por respostas do piloto | 4.2 | ATC Engine | 05, 06 | R04 | 5 | U |
| ATC-072 | Sequência de handoffs de referência | 4.2 | ATC Engine, Flight Session Manager | 05, 06 | R04 | 5 | S |
| ATC-073 | Sem troca arbitrária de estação | 4.2 | ATC Engine | 05, 06 | R04 | 3, 5 | S |
| ATC-074 | Lógica de comunicação aeronáutica | 4.2 | ATC Engine, ATC Agent | 05 | R04 | 3, 5 | R, S |
| ATC-075 | Acompanhar frequência e respeitar handoff | 4.2 | ATC Engine, Radio Frequency Manager | 06 | R04 | 3, 5 | S |
| ATC-076 | Piloto não troca de frequência | 4.2 | ATC Engine | 05, 06 | R04 | 5 | S |
| ATC-077 | Fraseologia realista | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3, 5 | R, S |
| ATC-078 | Fraseologia ICAO | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | R |
| ATC-079 | Fraseologia FAA | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | R |
| ATC-080 | Fraseologia DECEA | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | R |
| ATC-081 | Publicações AIP | 4.3 | ATC Engine | 05 | R04 | 3 | R |
| ATC-082 | Seleção regional e linguística | 4.3 | ATC Engine, Configuration Manager, User Interface | 05, 14 | R04 | 3 | U, M |
| ATC-083 | Inglês aeronáutico | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | S |
| ATC-084 | Português aeronáutico brasileiro | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | S |
| ATC-085 | Outros idiomas e variantes | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 9 | R |
| ATC-086 | Ordem das informações | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | U |
| ATC-087 | Readbacks | 4.3 | ATC Engine | 05 | R04 | 3 | U, S |
| ATC-088 | Terminologia adequada | 4.3 | ATC Engine, ATC Agent | 05 | R04 | 3 | U |
| ATC-089 | Solicitações de autorização | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3, 5 | U, S |
| ATC-090 | Solicitações de táxi | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-091 | Solicitações de decolagem | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-092 | Reportes de posição | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3, 5 | U, S |
| ATC-093 | Confirmações de altitude | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 5 | U, S |
| ATC-094 | Solicitações de descida | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 5 | U, S |
| ATC-095 | Compreensão de readbacks | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-096 | Solicitações de vetoração | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 5 | U, S |
| ATC-097 | Solicitações de aproximação | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 5 | U, S |
| ATC-098 | Comunicação de emergência | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-099 | Solicitação de repetição | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-100 | Correção de readback incorreto | 4.3 | ATC Agent, ATC Engine | 05, 08 | R04 | 3 | U, S |
| ATC-101 | Motor fornece ações permitidas | 7.1 | ATC Engine, ATC Agent | 05, 08 | R04 | 3 | U, I |
| ATC-102 | Resposta à transmissão do PM | 7.2 | ATC Engine, ATC Agent, PM Agent | 05, 08 | R04 | 7 | S |
| ATC-103 | Motor operacional determinístico | 13 | ATC Engine | 05 | R04 | 3 | U |
| ATC-104 | Motor valida eventos e decisões | 13, 7.1 | ATC Engine, ATC Agent | 05, 15 | R04 | 3 | U |
| ATC-105 | Validação: no solo | 13 | ATC Engine | 05 | R04 | 3 | U |
| ATC-106 | Validação: taxiway presente no cenário | 13 | ATC Engine, Taxiway Graph Engine | 05, 07 | R04 | 4 | U |
| ATC-107 | Validação: na cabeceira | 13 | ATC Engine, Airport Facilities Manager | 05, 07 | R04 | 3 | U |
| ATC-108 | Validação: autorizado a cruzar pista | 13 | ATC Engine | 05 | R04 | 4 | U |
| ATC-109 | Validação: autorizado a decolar | 13 | ATC Engine | 05 | R04 | 3 | U |
| ATC-110 | Validação: em aproximação | 13 | ATC Engine | 05 | R04 | 5 | U |
| ATC-111 | Validação: setor representado | 13 | ATC Engine, Simulator Database Manager | 05 | R04 | 5 | U |
| ATC-112 | Validação: altitude autorizada | 13 | ATC Engine | 05 | R04 | 5 | U |
| ATC-113 | Validação: frequência correta | 13 | ATC Engine, Radio Frequency Manager | 05, 06 | R04 | 3 | U |
| ATC-114 | Validação: tráfego conflitante | 13 | ATC Engine, Traffic Monitor | 05, 12 | R04 | 8 | U |
| ATC-115 | Validação: restrição operacional | 13 | ATC Engine | 05 | R04 | 3 | U |
| AI-001 | Permitido × esclarecimento | 4.3 | ATC Agent, ATC Engine | 08 | R05 | 3 | U, S |
| AI-002 | Nunca inventar | 4.3 | ATC Agent, PM Agent, ATC Engine | 08, 15 | R05 | 3 | U, S |
| AI-003 | Dois agentes principais | 7 | ATC Agent, PM Agent | 08 | R05 | 3, 7 | R |
| AI-004 | Mesmo modelo ou modelos diferentes | 7 | AI Provider Manager, ATC Agent, PM Agent | 08, 09 | R05 | 7 | I |
| AI-005 | Agentes independentes | 7 | ATC Agent, PM Agent | 08, 15 | R05 | 7 | R, U |
| AI-006 | ATC AI exclusivo de ATC | 7.1 | ATC Agent | 08 | R05 | 3 | U, S |
| AI-007 | Contexto do ATC AI | 7.1 | ATC Agent, Flight Session Manager | 08 | R05 | 3 | U |
| AI-008 | Condicionado ao controlador ativo | 7.1 | ATC Agent, ATC Engine | 08 | R05 | 3 | U, S |
| AI-009 | Ground não faz Approach | 7.1 | ATC Agent, ATC Engine | 05, 08 | R05 | 3 | U |
| AI-010 | Center não autoriza táxi | 7.1 | ATC Agent, ATC Engine | 05, 08 | R05 | 5 | U |
| AI-011 | Tower não assume Clearance | 7.1 | ATC Agent, ATC Engine | 05, 08 | R05 | 5 | U |
| AI-012 | Contexto operacional atualizado | 7.1 | ATC Agent, Flight Session Manager | 08 | R05 | 3 | U |
| AI-013 | IA não calcula dados críticos | 7.1 | ATC Agent, ATC Engine | 08, 15 | R05 | 3 | U |
| AI-014 | IA interpreta e formula | 7.1 | ATC Agent | 08 | R05 | 3 | I |
| AI-015 | Compartilhamento entre agentes | 7.3 | Flight Session Manager, ATC Agent, PM Agent | 08 | R05 | 3, 7 | I |
| AI-016 | Conteúdo do estado compartilhado | 7.3 | Flight Session Manager | 08, 13 | R05 | 3, 7 | U |
| AI-017 | Papéis e permissões preservados | 7.3 | ATC Agent, PM Agent | 08, 15 | R05 | 7 | U |
| AI-018 | Sem conversa desnecessária entre modelos | 7.3 | ATC Agent, PM Agent, AI Provider Manager | 08 | R05 | 7 | S |
| AI-019 | Estado centralizado com eventos | 7.3 | Flight Session Manager | 02, 08 | R05 | 3 | R, U |
| AI-020 | Mesmo modelo sem mistura | 7.3 | ATC Agent, PM Agent, AI Provider Manager | 08 | R05 | 7 | I |
| AI-021 | Preferência por serviços já assinados | 8 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-022 | Claude Pro como primeira opção | 2, 8, 8.1 | AI Provider Manager | 09 | R05 | 3 | R, I |
| AI-023 | Preferência condicionada ao Claude Code | 8.1 | AI Provider Manager | 09 | R05 | 0 | R |
| AI-024 | Claude Code como processo externo | 8.1 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-025 | Resposta estruturada e contexto de sessão | 8.1 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-026 | Sessões separadas ATC e PM | 8.1 | AI Provider Manager, ATC Agent, PM Agent | 09 | R05 | 7 | I |
| AI-027 | Limites, rate limits e interrupções | 8.1 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-028 | Esgotamento da assinatura | 8.1 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-029 | ChatGPT Plus/Pro | 8.2 | AI Provider Manager | 09 | R05 | 9 | R, I |
| AI-030 | Gemini | 8.2 | AI Provider Manager | 09 | R05 | 9 | R, I |
| AI-031 | Outras assinaturas | 8.2 | AI Provider Manager | 09 | R05 | 9 | R |
| AI-032 | Sem presumir acesso ilimitado | 8.2 | AI Provider Manager | 09 | R05 | 3 | R |
| AI-033 | Chaves de API como alternativa | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | I |
| AI-034 | Anthropic API | 8.3 | AI Provider Manager | 09 | R05 | 3, 9 | I |
| AI-035 | OpenAI API | 8.3 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-036 | Google Gemini API | 8.3 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-037 | DeepSeek API | 8.3 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-038 | Outros provedores de API | 8.3 | AI Provider Manager | 09 | R05 | 9 | R, I |
| AI-039 | AI Provider Manager | 8.3 | AI Provider Manager | 02, 09 | R05 | 3 | R |
| AI-040 | Troca de provedor sem alterar lógica | 8.3 | AI Provider Manager, ATC Agent, PM Agent | 09 | R05 | 3 | I |
| AI-041 | Configurar provedor | 8.3 | AI Provider Manager, Configuration Manager, User Interface | 09, 14 | R05 | 3 | I |
| AI-042 | Configurar modelo | 8.3 | AI Provider Manager, Configuration Manager, User Interface | 09, 14 | R05 | 3 | I |
| AI-043 | Configurar API key | 8.3 | AI Provider Manager, Configuration Manager, User Interface | 09, 14, 15 | R05 | 3 | I |
| AI-044 | Configurar temperatura | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-045 | Configurar limites de resposta | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-046 | Configurar parâmetros de inferência | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-047 | Configurar timeout | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-048 | Configurar tentativas automáticas | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-049 | Configurar contexto | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-050 | Configurar limites de custo | 8.3 | AI Provider Manager, Configuration Manager | 09 | R05 | 3 | U |
| AI-051 | Modelo barato e modelo avançado | 8.3 | AI Provider Manager | 09 | R05 | 3, 9 | U, I |
| AI-052 | Modelos diferentes para ATC e PM | 8.3 | AI Provider Manager | 09 | R05 | 7 | R, I |
| AI-053 | Ollama | 8.4 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-054 | LM Studio | 8.4 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-055 | llama.cpp | 8.4 | AI Provider Manager | 09 | R05 | 9 | I |
| AI-056 | Outros servidores locais | 8.4 | AI Provider Manager | 09 | R05 | 9 | R, I |
| AI-057 | Conectar modelo local | 8.4 | AI Provider Manager, Configuration Manager, User Interface | 09 | R05 | 9 | I, M |
| AI-058 | Alternar modalidades nas configurações | 8.5 | AI Provider Manager, Configuration Manager, User Interface | 09, 14 | R05 | 3, 9 | I, M |
| AI-059 | Independência de provedor | 8.5 | ATC Engine, Simulator Database Manager, Flight Session Manager, PM Agent | 02, 09 | R05 | 0 | R |
| AI-060 | Fallback automático | 8.5 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-061 | Recuperação de falhas | 8.5 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-062 | Limitação de requisições | 8.5 | AI Provider Manager | 09 | R05 | 3 | U |
| AI-063 | Cache | 8.5 | AI Provider Manager | 09 | R05 | 9 | U |
| AI-064 | Controle de custo | 8.5 | AI Provider Manager | 09 | R05 | 3 | U |
| AI-065 | Monitoramento de tokens | 8.5 | AI Provider Manager, Logging and Diagnostics | 09 | R05 | 3 | I |
| AI-066 | Monitoramento de latência | 8.5 | AI Provider Manager, Logging and Diagnostics | 09 | R05 | 3 | I |
| AI-067 | Tratamento de rate limits | 8.5 | AI Provider Manager | 09 | R05 | 3 | I |
| AI-068 | Modo sem internet | 8.5 | AI Provider Manager | 09 | R05 | 3, 9 | I |
| AI-069 | Contingência determinística | 8.5 | ATC Engine, AI Provider Manager | 08, 09 | R05 | 3 | I, S |
| AI-070 | Interpretação considerando o estado | 9 | ATC Agent, PM Agent | 08 | R05 | 3 | U, S |
| AI-071 | Exclusivamente comunicação aeronáutica | 4.3, 11 | ATC Agent | 08, 15 | R05 | 3 | U, S |
| AI-072 | Sem preâmbulos e rótulos | 11 | ATC Agent | 08, 15 | R05 | 3 | U |
| AI-073 | Sem explicações e comentários | 11 | ATC Agent | 08, 15 | R05 | 3 | U |
| AI-074 | Sem marcações e emojis | 11 | ATC Agent | 08, 15 | R05 | 3 | U |
| AI-075 | Só o campo de transmissão é exibido e falado | 11 | ATC Agent, User Interface, TTS Engine | 08, 14 | R05 | 3 | U, I |
| AI-076 | Campos internos ocultos | 11 | ATC Agent, User Interface, TTS Engine | 08, 15 | R05 | 3 | U |
| AI-077 | Contrato de resposta estruturado | 11 | ATC Agent, PM Agent, ATC Engine | 08, 15 | R04 | 3 | U |
| AI-078 | Campos conceituais do contrato | 11 | ATC Agent, ATC Engine | 08 | R04 | 0 | R |
| AI-079 | Validação de saída | 11 | ATC Engine, ATC Agent | 08, 15 | R04 | 3 | U |
| AI-080 | Verificação de permissões da resposta | 11 | ATC Engine, ATC Agent | 08, 15 | R04 | 3 | U |
| AI-081 | Filtros de fraseologia | 11 | ATC Agent | 08, 15 | R04 | 3 | U |
| AI-082 | Resposta incompatível não transmitida | 11 | ATC Engine, ATC Agent | 08, 15 | R04 | 3 | U, S |
| TAXI-001 | Estrutura do aeroporto conhecida | 5 | Taxiway Graph Engine, Airport Facilities Manager, ATC Engine | 07 | R03 | 4 | I |
| TAXI-002 | Grafo a partir do simulador | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-003 | Nós de táxi | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-004 | Segmentos de taxiway | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-005 | Interseções | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-006 | Hold short no grafo | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-007 | Pistas no grafo | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-008 | Pontos de estacionamento | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-009 | Gates no grafo | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-010 | Entradas e saídas de pista | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-011 | Caminhos fechados e restrições | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-012 | Algoritmo de roteamento | 5 | Taxiway Graph Engine | 07 | R03 | 4 | R, U |
| TAXI-013 | Posição atual e destino | 5 | Taxiway Graph Engine, Aircraft State Monitor | 07 | R03 | 4 | U |
| TAXI-014 | Rota válida | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-015 | Instrução de táxi transmitida | 5 | Taxiway Graph Engine, ATC Engine, ATC Agent | 05, 07 | R03 | 4 | U |
| TAXI-016 | Progresso em tempo real | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | S |
| TAXI-017 | Taxiway errada | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | S |
| TAXI-018 | Parada indevida | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | S |
| TAXI-019 | Ultrapassagem de ponto de espera | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | S |
| TAXI-020 | Progressive taxi | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | S |
| TAXI-021 | Taxiways sem identificação | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-022 | Dados incompletos | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-023 | Interseções complexas | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-024 | Múltiplas pistas | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-025 | Aeronaves grandes | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-026 | Largura e peso | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-027 | Vias fechadas | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | U |
| TAXI-028 | Cenários de terceiros | 5 | Taxiway Graph Engine, Airport Facilities Manager | 07 | R03 | 4 | M |
| TAXI-029 | Divergência cenário × cartas | 5 | Taxiway Graph Engine, Optional Charts Manager | 07, 11 | R03 | 4, 6 | U |
| TAXI-030 | Orientação fundamentada no grafo | 5 | Taxiway Graph Engine, ATC Agent, ATC Engine | 07, 15 | R03 | 4 | U |
| TAXI-031 | Não inventar vias | 5 | Taxiway Graph Engine | 07 | R03 | 4 | U |
| TAXI-032 | Indisponível, alternativa ou recusa | 5 | Taxiway Graph Engine, ATC Engine | 07 | R03 | 4 | U, S |
| PM-001 | Copiloto PM | 7.2 | PM Agent | 08 | R05 | 7 | S, M |
| PM-002 | Conversar com o piloto | 7.2 | PM Agent | 08 | R05 | 7 | M |
| PM-003 | Monitorar dados de voo | 7.2 | PM Agent, Aircraft State Monitor | 08 | R05 | 7 | I |
| PM-004 | Acompanhar fase operacional | 7.2 | PM Agent, Flight Session Manager | 08 | R05 | 7 | S |
| PM-005 | Acompanhar instruções ATC | 7.2 | PM Agent, Flight Session Manager | 08 | R05 | 7 | S |
| PM-006 | Preparação para decolagem | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-007 | Monitorar checklists | 7.2 | PM Agent, Aircraft State Monitor | 08 | R05 | 7 | S |
| PM-008 | Acompanhar configurações | 7.2 | PM Agent, Aircraft State Monitor | 08 | R05 | 7 | S |
| PM-009 | Auxiliar na navegação | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-010 | Acompanhar descida e aproximação | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-011 | Procedimentos de pouso | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-012 | Verificar readbacks | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-013 | Informar desvios | 7.2 | PM Agent, Aircraft State Monitor | 08 | R05 | 7 | S |
| PM-014 | Consultar dados do cenário | 7.2 | PM Agent, Simulator Database Manager | 08 | R05 | 7 | S |
| PM-015 | Informações operacionais | 7.2 | PM Agent | 08 | R05 | 7 | U |
| PM-016 | Briefing de aproximação | 7.2 | PM Agent, Simulator Database Manager | 08 | R05 | 7 | S |
| PM-017 | Avisar alterações de frequência | 7.2 | PM Agent, Radio Frequency Manager | 08 | R05 | 7 | S |
| PM-018 | Auxiliar comunicação com ATC | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-019 | Comunicar com ATC em nome do piloto | 7.2 | PM Agent, ATC Engine | 08 | R05 | 7 | S |
| PM-020 | Verificação antes de transmitir | 7.2 | PM Agent, ATC Engine, Radio Frequency Manager | 08 | R05 | 7 | U, S |
| PM-021 | Retorno ao piloto e readback | 7.2 | PM Agent | 08 | R05 | 7 | S |
| PM-022 | PM respeita a frequência selecionada | 7.2 | PM Agent, Radio Frequency Manager, ATC Station Resolver | 06, 08 | R05 | 7 | U |
| PM-023 | Autonomia: somente aconselhamento | 7.2 | PM Agent | 08, 15 | R05 | 7 | U |
| PM-024 | Autonomia: assistência de comunicação | 7.2 | PM Agent | 08, 15 | R05 | 7 | U |
| PM-025 | Autonomia: tarefas autorizadas do cockpit | 7.2 | PM Agent | 08, 15 | R05 | 7 | U, M |
| PM-026 | Autonomia: automação ampliada | 7.2 | PM Agent | 08, 15 | R05 | 7 | R |
| PM-027 | Comando separado de comunicação | 7.2 | PM Agent | 08, 15 | R05 | 7 | R |
| PM-028 | Sem permissão irrestrita | 7.2 | PM Agent | 08, 15 | R05 | 7 | U |
| PM-029 | Limites das ações delegadas | 7.2 | PM Agent | 08, 15 | R05 | 7 | U |
| PM-030 | Registro das ações delegadas | 7.2 | PM Agent, Logging and Diagnostics | 08, 15 | R05 | 7 | I |
| PM-031 | Interrupção imediata | 7.2 | PM Agent, User Interface | 08, 15 | R05 | 7 | I, M |
| AUD-001 | Ativação por PTT ou outro mecanismo | 9 | STT Engine, User Interface | 10 | R06 | 3 | M |
| AUD-002 | Captura do microfone | 9 | STT Engine | 10 | R06 | 3 | I |
| AUD-003 | Transcrição por STT | 9 | STT Engine | 10 | R06 | 3 | I |
| AUD-004 | Encaminhamento ao agente | 9 | STT Engine, ATC Agent, PM Agent | 10, 08 | R06 | 3, 7 | I |
| AUD-005 | Resposta ao TTS | 9 | TTS Engine | 10 | R06 | 3 | I |
| AUD-006 | STT de fraseologia | 9 | STT Engine | 10 | R06 | 3, 9 | I |
| AUD-007 | STT local | 9 | STT Engine | 10 | R06 | 3 | R, I |
| AUD-008 | STT em nuvem | 9 | STT Engine | 10 | R06 | 9 | R, I |
| AUD-009 | Configurar dispositivo de entrada | 9 | STT Engine, Configuration Manager, User Interface | 10, 14 | R06 | 3 | M |
| AUD-010 | Configurar idioma | 9 | STT Engine, Configuration Manager | 10 | R06 | 3 | I |
| AUD-011 | Configurar sensibilidade | 9 | STT Engine, Configuration Manager | 10 | R06 | 3 | I |
| AUD-012 | Configurar push-to-talk | 9, 14 | STT Engine, Configuration Manager, User Interface | 10, 14 | R06 | 3 | M |
| AUD-013 | Configurar VAD | 9 | STT Engine, Configuration Manager | 10 | R06 | 3, 9 | I |
| AUD-014 | Configurar cancelamento de ruído | 9 | STT Engine, Configuration Manager | 10 | R06 | 9 | I |
| AUD-015 | Configurar tratamento de áudio | 9 | STT Engine, Configuration Manager | 10 | R06 | 9 | I |
| AUD-016 | Configurar timeout | 9 | STT Engine, Configuration Manager | 10 | R06 | 3 | U |
| AUD-017 | Confirmação de transcrição | 9 | STT Engine, Configuration Manager, User Interface | 10, 14 | R06 | 3 | M |
| AUD-018 | ATC × PM distinguidos | 9 | STT Engine, ATC Agent, PM Agent | 10, 08 | R06 | 3, 7 | S |
| AUD-019 | Seleção confiável de destinatário | 9 | STT Engine, User Interface | 10 | R06 | 3, 7 | M |
| AUD-020 | Voz automática | 10 | TTS Engine | 10 | R06 | 3, 7 | I |
| AUD-021 | TTS local | 10 | TTS Engine | 10 | R06 | 3 | R, I |
| AUD-022 | TTS comercial ou de provedores | 10 | TTS Engine | 10 | R06 | 9 | R, I |
| AUD-023 | Diferentes vozes | 10 | TTS Engine, Configuration Manager | 10 | R06 | 3, 9 | M |
| AUD-024 | Vozes masculinas e femininas | 10 | TTS Engine | 10 | R06 | 9 | M |
| AUD-025 | Diferentes sotaques | 10 | TTS Engine | 10 | R06 | 9 | M |
| AUD-026 | TTS em inglês aeronáutico | 10 | TTS Engine | 10 | R06 | 3 | M |
| AUD-027 | TTS em português brasileiro | 10 | TTS Engine | 10 | R06 | 3 | M |
| AUD-028 | Perfis de voz dos controladores | 10 | TTS Engine, Configuration Manager | 10 | R06 | 9 | U |
| AUD-029 | Voz por estação | 10.1 | TTS Engine, ATC Engine | 10 | R06 | 3, 9 | S |
| AUD-030 | Seleção aleatória por sessão | 10.1 | TTS Engine, Flight Session Manager | 10 | R06 | 9 | U |
| AUD-031 | Seleção de voz configurável | 10.1, 14 | TTS Engine, Configuration Manager, User Interface | 10, 14 | R06 | 9 | I |
| AUD-032 | Voz consistente | 10.1 | TTS Engine, Flight Session Manager | 10 | R06 | 3 | U, S |
| AUD-033 | Sensação de transmissão VHF | 10.2 | Radio Audio Processor | 10 | R06 | 9 | M |
| AUD-034 | Efeito: passa-faixa | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-035 | Efeito: limitação de frequência | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-036 | Efeito: compressão dinâmica | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-037 | Efeito: saturação | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-038 | Efeito: ruído de rádio | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-039 | Efeito: interferência | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-040 | Efeito: estática | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-041 | Efeito: squelch | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-042 | Efeito: cortes de transmissão | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-043 | Efeito: modulação | 10.2 | Radio Audio Processor | 10 | R06 | 9 | U |
| AUD-044 | Outros efeitos | 10.2 | Radio Audio Processor | 10 | R06 | 9 | R |
| AUD-045 | Inteligibilidade | 10.2 | Radio Audio Processor | 10 | R06 | 9 | I |
| AUD-046 | Intensidade dos efeitos | 10.2 | Radio Audio Processor, Configuration Manager, User Interface | 10, 14 | R06 | 9 | U |
| AUD-047 | Áudio ATC × PM | 10.2 | Radio Audio Processor, TTS Engine | 10 | R06 | 7, 9 | U |
| TRF-001 | Duas modalidades independentes | 12 | Traffic Monitor, External Traffic Provider, AI Traffic Injector, Configuration Manager | 12 | R07 | 8 | I |
| TRF-002 | Observar tráfego nativo | 12 | Traffic Monitor, SimConnect Bridge | 12 | R07 | 8 | M |
| TRF-003 | ATC usa o tráfego | 12 | ATC Engine, Traffic Monitor | 05, 12 | R07 | 8 | S |
| TRF-004 | Tráfego externo opcional | 12 | External Traffic Provider | 12 | R07 | 8 | I |
| TRF-005 | Flightradar24 | 12 | External Traffic Provider | 12 | R07 | 8 | R, I |
| TRF-006 | OpenSky Network | 12 | External Traffic Provider | 12 | R07 | 8 | R, I |
| TRF-007 | ADS-B Exchange | 12 | External Traffic Provider | 12 | R07 | 8 | R, I |
| TRF-008 | ADS-B.fi | 12 | External Traffic Provider | 12 | R07 | 8 | R, I |
| TRF-009 | Outros provedores de tráfego | 12 | External Traffic Provider | 12 | R07 | 8 | R |
| TRF-010 | Respeito a autenticação e limites | 12 | External Traffic Provider | 12 | R07 | 8 | U, R |
| TRF-011 | Consultar aeronaves próximas | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | I |
| TRF-012 | Latitude e longitude do tráfego | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | U |
| TRF-013 | Altitude do tráfego | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | U |
| TRF-014 | Heading e velocidade do tráfego | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | U |
| TRF-015 | Callsign e identificação | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | U |
| TRF-016 | Origem dos dados de tráfego | 12.1 | External Traffic Provider, Traffic Monitor | 12 | R07 | 8 | U |
| TRF-017 | Atualização de posições | 12.1 | External Traffic Provider, Traffic Monitor, AI Traffic Injector | 12 | R07 | 8 | I |
| TRF-018 | Objetos compatíveis com o MSFS | 12.1 | AI Traffic Injector, SimConnect Bridge | 12 | R07 | 8 | M |
| TRF-019 | Movimento dos objetos injetados | 12.1 | AI Traffic Injector, SimConnect Bridge | 12 | R07 | 8 | M |
| TRF-020 | Mecanismo de AI Objects | 12.1 | AI Traffic Injector, SimConnect Bridge | 03, 12 | R07 | 8 | R, M |
| TRF-021 | Interpolação | 12.1 | AI Traffic Injector | 12 | R07 | 8 | U |
| TRF-022 | Suavidade de movimento | 12.1 | AI Traffic Injector | 12 | R07 | 8 | M |
| TRF-023 | Sincronização temporal | 12.1 | AI Traffic Injector, External Traffic Provider | 12 | R07 | 8 | U |
| TRF-024 | Identificação duplicada | 12.1 | AI Traffic Injector, External Traffic Provider | 12 | R07 | 8 | U |
| TRF-025 | Aeronaves desaparecidas | 12.1 | AI Traffic Injector | 12 | R07 | 8 | U |
| TRF-026 | Aeronaves fora da área | 12.1 | AI Traffic Injector | 12 | R07 | 8 | U |
| TRF-027 | Mapeamento de modelos | 12.1 | AI Traffic Injector | 12 | R07 | 8 | U, M |
| TRF-028 | Limite de objetos simultâneos | 12.1 | AI Traffic Injector | 12 | R07 | 8 | U |
| TRF-029 | Consumo de recursos do tráfego | 12.1 | AI Traffic Injector | 12, 16 | R07 | 8 | M |
| TRF-030 | Limpeza de objetos | 12.1 | AI Traffic Injector, SimConnect Bridge | 12 | R07 | 8 | M |
| TRF-031 | Sem duplicação com tráfego nativo | 12.1 | AI Traffic Injector, Traffic Monitor | 12 | R07 | 8 | U, M |
| TRF-032 | Injeção completamente opcional | 12.1 | AI Traffic Injector, Configuration Manager | 12 | R07 | 8 | I |
| TRF-033 | Escolha do usuário sobre o tráfego | 12.1 | Configuration Manager, User Interface, AI Traffic Injector | 12, 14 | R07 | 8 | M |
| TRF-034 | Provedor separado do ATC | 12.1 | External Traffic Provider, Traffic Monitor, ATC Engine | 02, 12 | R07 | 0 | R |
| CHT-001 | Cartas opcionais, não dependência | 6.4 | Optional Charts Manager | 11 | R11 | 6 | I |
| CHT-002 | Visualização ou links futuros | 6.4 | Optional Charts Manager, User Interface | 11 | R11 | 6 | R, M |
| CHT-003 | DECEA / AISWEB | 6.4 | Optional Charts Manager | 11 | R11 | 6 | R |
| CHT-004 | Navigraph | 6.4 | Optional Charts Manager | 11 | R11 | 6 | R |
| CHT-005 | FAA e outras fontes | 6.4 | Optional Charts Manager | 11 | R11 | 6 | R |
| CHT-006 | Respeito às condições das fontes | 6.4 | Optional Charts Manager | 11 | R11 | 6 | R |
| CHT-007 | Cartas não são fonte de verdade | 6.4 | Optional Charts Manager, ATC Engine | 11 | R11 | 6 | R |
| CHT-008 | Cartas não preenchem lacunas | 6.4 | Optional Charts Manager, Simulator Database Manager | 11 | R11 | 6 | U |
| CHT-009 | Cartas não substituem dados | 6.4 | Optional Charts Manager, Simulator Database Manager | 11 | R11 | 6 | U |
| CHT-010 | Divergência: prevalece o simulador | 6.4 | Optional Charts Manager, ATC Engine | 11 | R11 | 6 | U |
| CHT-011 | Sem alteração silenciosa do banco | 6.2 | Optional Charts Manager, Simulator Database Manager | 11, 13 | R11 | 6 | U, I |
| CHT-012 | Desativação completa | 6.4 | Optional Charts Manager, Configuration Manager | 11 | R11 | 6 | I |
| CHT-013 | Fonte, data/ciclo e natureza externa | 6.4 | Optional Charts Manager, User Interface | 11, 14 | R11 | 6 | M |
| UI-001 | Interface gráfica Windows | 14 | User Interface | 14 | R08 | 1 | M |
| UI-002 | Ver conexão com o simulador | 14 | User Interface, SimConnect Bridge | 14 | R08 | 1 | M |
| UI-003 | Ver estado da aeronave | 14 | User Interface, Aircraft State Monitor | 14 | R08 | 1 | M |
| UI-004 | Ver aeroporto atual | 14 | User Interface, Airport Facilities Manager | 14 | R08 | 1 | M |
| UI-005 | Ver fase do voo | 14 | User Interface, Flight Session Manager | 14 | R08 | 3 | M |
| UI-006 | Ver controlador ativo | 14 | User Interface, ATC Engine | 14 | R08 | 3 | M |
| UI-007 | Ver frequência atual | 14 | User Interface, Radio Frequency Manager | 14 | R08 | 1 | M |
| UI-008 | Ver frequência em espera | 14 | User Interface, Radio Frequency Manager | 14 | R08 | 1 | M |
| UI-009 | Ver transcrições do ATC | 14 | User Interface, ATC Agent | 14 | R08 | 3 | M |
| UI-010 | Ver transcrições do PM | 14 | User Interface, PM Agent | 14 | R08 | 7 | M |
| UI-011 | Ver estado do STT | 14 | User Interface, STT Engine | 14 | R08 | 3 | M |
| UI-012 | Ver estado do TTS | 14 | User Interface, TTS Engine | 14 | R08 | 3 | M |
| UI-013 | Ver provedor e modelo de IA | 14 | User Interface, AI Provider Manager | 14 | R08 | 3 | M |
| UI-014 | Ver tráfego detectado | 14 | User Interface, Traffic Monitor | 14 | R08 | 8 | M |
| UI-015 | Ver tráfego injetado | 14 | User Interface, AI Traffic Injector | 14 | R08 | 8 | M |
| UI-016 | Ver informações de navegação | 14 | User Interface, Simulator Database Manager | 14 | R08 | 2, 6 | M |
| UI-017 | Ver estado e versão do banco | 14 | User Interface, Simulator Database Manager | 14 | R08 | 2 | M |
| UI-018 | Ver cartas externas | 14 | User Interface, Optional Charts Manager | 14, 11 | R08 | 6 | M |
| UI-019 | Ver plano de voo | 14 | User Interface, Flight Session Manager | 14 | R08 | 1 | M |
| UI-020 | Ver rota de táxi | 14 | User Interface, Taxiway Graph Engine | 14 | R08 | 4 | M |
| UI-021 | Sempre visível | 14 | User Interface | 14 | R08 | 1 | M |
| UI-022 | Segundo monitor | 14 | User Interface | 14 | R08 | 1 | M |
| UI-023 | Atalhos globais | 14 | User Interface, Configuration Manager | 14 | R08 | 1, 3 | M |
| UI-024 | Push-to-talk na interface | 14 | User Interface, STT Engine | 14 | R08 | 3 | M |
| UI-025 | Janela compacta | 14 | User Interface | 14 | R08 | 1 | M |
| UI-026 | Modo minimizado | 14 | User Interface | 14 | R08 | 1 | M |
| UI-027 | Painel de configurações | 14 | User Interface, Configuration Manager | 14 | R08 | 1 | M |
| UI-028 | Seleção de vozes | 14 | User Interface, TTS Engine, Configuration Manager | 14 | R08 | 9 | M |
| UI-029 | Seleção de modelos | 14 | User Interface, AI Provider Manager, Configuration Manager | 14 | R08 | 3 | M |
| UI-030 | Configuração de APIs | 14 | User Interface, AI Provider Manager, Configuration Manager | 14, 15 | R08 | 3 | M |
| UI-031 | Histórico de voo | 14 | User Interface, Flight Session Manager | 14 | R08 | 3 | M |
| UI-032 | Ferramenta de exportação/atualização | 14 | User Interface, Simulator Content Extractor | 14 | R08 | 2 | M |
| UI-033 | Diagnóstico de pacotes e cenários | 14 | User Interface, Simulator Content Extractor, Logging and Diagnostics | 14 | R08 | 2 | M |
| UI-034 | Funcional e discreta | 14 | User Interface | 14 | R08 | 1–9 | M |
| SEC-001 | Sem contornar termos | 2 | AI Provider Manager, External Traffic Provider, Optional Charts Manager | 09, 15 | R05 | 0 | R |
| SEC-002 | Sem engenharia reversa de autenticação | 8 | AI Provider Manager | 09, 15 | R05 | 1–9 | R |
| SEC-003 | Sem scraping | 12 | External Traffic Provider, Optional Charts Manager | 12, 15 | R07 | 8 | R |
| SEC-004 | Somente simulação | 16 | Todos os módulos | 15 | R10 | 1 | R |
| SEC-005 | Validação de informações | 16 | Todos os módulos | 15 | R10 | 1–9 | U |
| SEC-006 | Proteção de API keys | 16 | AI Provider Manager, Configuration Manager, Logging and Diagnostics | 15 | R08 | 3 | R, I |
| SEC-007 | Armazenamento seguro de credenciais | 16 | Configuration Manager | 15 | R08 | 3 | I |
| SEC-008 | Logs | 16 | Logging and Diagnostics | 15 | R08 | 1 | I |
| SEC-009 | Tratamento de exceções | 16 | Todos os módulos | 15 | R10 | 1–9 | U, I |
| SEC-010 | Instruções maliciosas externas | 16 | ATC Agent, PM Agent, ATC Engine | 15 | R05 | 3 | U, S |
| SEC-011 | Prevenção de alucinações | 16 | ATC Agent, PM Agent, ATC Engine | 15 | R05 | 3 | S |
| SEC-012 | Auditoria de decisões | 16 | ATC Engine, Logging and Diagnostics | 15 | R10 | 3 | I |
| SEC-013 | Interrupção de emergência dos agentes | 16 | ATC Agent, PM Agent, User Interface | 15 | R10 | 3, 7 | I, M |
| SEC-014 | Sem comandos arbitrários ao simulador | 16 | ATC Agent, PM Agent, SimConnect Bridge | 15 | R05 | 3, 7 | R, U |
| SEC-015 | Camada de permissões | 16 | PM Agent, ATC Engine, SimConnect Bridge | 02, 15 | R05 | 3, 7 | U, I |
