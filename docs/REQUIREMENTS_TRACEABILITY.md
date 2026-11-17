# Rastreabilidade de requisitos

**Estado: esqueleto.** O esquema de identificadores e o mapa por seção estão definidos; a extração requisito a requisito ainda não foi feita (primeira tarefa da Fase 0). Nenhum requisito do master prompt foi descartado.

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

## Matriz de requisitos

A preencher na Fase 0. Colunas exigidas pelo master prompt (seção 20.3):

| ID | Requisito | Seção de origem | Módulo(s) | Documento(s) | Agente/frente | Fase | Teste(s) | Critério de aceitação |
|---|---|---|---|---|---|---|---|---|
| — | *(nenhum requisito extraído ainda)* | | | | | | | |
