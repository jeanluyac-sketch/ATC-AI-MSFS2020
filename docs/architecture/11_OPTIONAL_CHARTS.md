# 11 — Cartas externas opcionais

## 1. Cabeçalho

- **Estado:** v1 (Fase 0, consolidação C5, 2026-12-10), escrito pelo arquiteto-chefe. Sem código de aplicação.
- **Módulo dono:** Optional Charts Manager (02 §2, linha 19), assembly isolado.
- **Fontes:** `R11_OPTIONAL_CHARTS.md` (principal); ADR-0001, ADR-0002, ADR-0015, **ADR-0017** (decisão: só links na primeira versão, desligado por padrão, sem cache); 02 §3 regra 4.
- **Requisitos cobertos (21; seção 9):** FR-009; DATA-041, DATA-044, DATA-054; TAXI-029; CHT-001 a CHT-013; UI-018.

### 1.1 Regra central

Cartas externas são recurso **opcional, separado e desativável**. Nunca são fonte de verdade, nunca preenchem lacunas nem substituem dados do simulador, e nunca chegam ao ATC: em divergência, vale o simulador (CHT-007 a CHT-011; ADR-0001, ADR-0002, ADR-0015). O controlador não consulta cartas; o piloto consulta.

## 2. Módulo dono: Optional Charts Manager

- **Responsabilidade.** Dado um código ICAO, oferecer **links** para as páginas oficiais de cartas daquele aeroporto, com selo de fonte, data/ciclo e natureza externa (ADR-0017). Em fase posterior, opcionalmente, um visualizador (3.4).
- **Entradas.** Só o código ICAO, vindo da UI (aeroporto atual ou digitado pelo usuário). Configuração: recurso ligado/desligado (desligado por padrão), fontes habilitadas.
- **Saídas.** Lista de `ExternalChartRef` para a UI.
- **Dependências.** Nenhuma com o banco operacional, o ATC Engine, os agentes, o Taxiway Graph Engine, o `ISimConnectBridge` ou o Simulator Database Manager (02 §3 regra 4). Só `Contracts` (o tipo `ExternalChartRef`) e infraestrutura.
- **Interfaces.** `IChartsFeature` (3.3), registrada no Composition Root **só** se o recurso estiver ligado; desligado, o assembly nem é carregado.
- **Eventos.** Nenhum publicado no barramento operacional. Registro de consultas em log próprio (fonte, ICAO, data), sem dados pessoais.
- **Falhas.** Qualquer erro do módulo fica no painel de cartas e **nunca afeta o ATC** (códigos em 3.3).

## 3. Contratos técnicos

### 3.1 Veredito por fonte (R11, consulta de 2026-12-07)

| Fonte | Versão 1 (links) | Visualizador futuro | Observações |
|---|---|---|---|
| DECEA / AISWEB | **sim**, links para as páginas do portal | possível com chave **pessoal do usuário**, obtida por formulário do DECEA; 40 requisições/min; atribuição obrigatória "Fonte: Departamento de Controle do Espaço Aéreo - DECEA" | armazenamento/cache ambíguo nos termos: leitura conservadora, sem cache; Política de Uso integral não lida (R11 §6) |
| FAA d-TPP | **sim**, links | primeira candidata (produtos digitais apontados como domínio público, PDFs, ciclo de 28 dias) | termos lidos só por trecho de busca (páginas da FAA com HTTP 403); só EUA |
| Navigraph | não | **indisponível**: a Charts API é concedida só a apps dentro do simulador, proíbe cache e exige assinatura do usuário (R11 §2 Q02) | não reconferido pelo arquiteto-chefe; irrelevante para a v1 |
| Outras (por exemplo Chartfox) | — | não avaliadas | — |

Nenhum termo lido trata de aplicativo pessoal de **código público**; se o proprietário quiser um visualizador, perguntar aos provedores (R11 §5).

### 3.2 Isolamento (R11 §4)

1. **Assembly próprio** para o Optional Charts Manager; nenhum assembly operacional o referencia, e ele não referencia tipos operacionais nem o `ISimConnectBridge`.
2. **Teste de arquitetura na CI** (doc 16) que falha em qualquer violação do item 1.
3. **Tipos separados:** `ExternalChartRef` e `ExternalChartSource`; nenhuma conversão para `Runway`, `Frequency`, `Procedure` ou qualquer tipo operacional; nenhuma leitura de carta por IA para extrair valores.
4. **Fluxo só de ida:** o módulo recebe o ICAO; nada volta ao núcleo.
5. **Armazenamento separado:** credenciais no `ICredentialStore` (doc 15); qualquer dado futuro em `ext_optional.db` ou pasta própria (ADR-0018), apagável por um botão "limpar cartas externas". Sem cache na v1.
6. **Limite local** de requisições para fontes com cota (AISWEB).

### 3.3 Contratos

```json
{
  "ExternalChartRef": {
    "source": "AISWEB|FAA_DTPP|LINK_ONLY",
    "icao": "XXXX", "title": "string",
    "url": "https://... (página oficial)",
    "cycleOrEffectiveDate": "string|null",
    "retrievedAt": "ISO-8601",
    "attribution": "texto exigido pela fonte, se houver",
    "disclaimer": "Carta externa; não faz parte do cenário do MSFS; não usada pelo ATC",
    "origin": "EXTERNAL"
  }
}
```

```text
interface IChartsFeature
    IReadOnlyList<ExternalChartRef> GetLinks(string icao)
    bool IsEnabled { get; }
```

Códigos (`CHT_`): `CHT_DISABLED`, `CHT_NO_CREDENTIAL`, `CHT_RATE_LIMITED`, `CHT_SOURCE_UNAVAILABLE`, `CHT_NOT_ELIGIBLE`.

### 3.4 Visualizador futuro (fora da v1)

Só depois de: termos integrais lidos; credencial do próprio usuário; decisão do proprietário. FAA primeiro, AISWEB depois. Visualizador de PDF/imagem em WPF com .NET 10: viabilidade **a testar** (R11 §6). Mesmo com visualizador, as regras de 3.2 continuam valendo.

### 3.5 Interface

Painel próprio (doc 14), com **selo fixo e não ocultável** no cabeçalho: fonte, data/ciclo e "externa ao cenário do MSFS; não usada pelo ATC" (CHT-013); cor e ícone distintos das telas operacionais (DATA-044). Desligar o recurso remove o painel por completo sem nenhum efeito no ATC (CHT-012).

## 4. Diagrama

```mermaid
flowchart LR
    UI[UI: painel de cartas] -- ICAO --> OCM[Optional Charts Manager]
    OCM -- links com selo --> UI
    OCM -. HTTPS .-> SRC[(Portais oficiais: AISWEB, FAA)]
    subgraph Operacional
        ENG[ATC Engine] --- DB[(sim_ops.db)]
    end
    OCM x--x ENG
    OCM x--x DB
```

(As ligações `x--x` indicam dependências **proibidas** e verificadas por teste.)

## 5. Critérios de aceitação

| Critério | IDs |
|---|---|
| Recurso desligado por padrão; desligado, o assembly não é carregado e o ATC funciona igual | CHT-001, CHT-012, FR-009 |
| Teste de arquitetura falha se algum módulo operacional referenciar o módulo de cartas ou vice-versa | DATA-041, CHT-007 a CHT-011, TAXI-029 |
| O banco operacional tem o mesmo hash de integridade antes e depois de usar o painel de cartas | CHT-011, FR-009 |
| Todo link exibido tem selo de fonte, data/ciclo e natureza externa | CHT-013, DATA-044, UI-018 |
| Nenhuma credencial ou carta no repositório (varredura) | CHT-006 |
| Links para AISWEB e FAA por ICAO | CHT-002, CHT-003, CHT-005 |
| Navigraph documentado como indisponível para app externo | CHT-004 |

## 6. Itens a validar

| ID | Item | Fase |
|---|---|---|
| V11-01 | Formato dos links por ICAO nos portais AISWEB e FAA | 6 |
| V11-02 | Termos integrais do AISWEB e disclaimer da FAA, antes de qualquer visualizador | 6 |

## 7. Riscos

Termos de fontes externas mudam e foram lidos em parte por trechos de busca; mitigado pela v1 só com links. Nenhum risco para o ATC, por construção.

## 8. Pendências para o arquiteto-chefe

| ID | Pendência | Resolução (2026-12-10) |
|---|---|---|
| P11-01 | Metadados de cartas (DATA-054) só existem se houver visualizador futuro; na v1, nenhum dado é guardado | Aceito |

## 9. Cobertura dos requisitos

| IDs | Situação |
|---|---|
| FR-009, CHT-001, CHT-002, CHT-007 a CHT-012 | coberto (1.1, 3.2, 5) |
| CHT-003, CHT-005 | coberto na forma de links; visualizador futuro condicionado |
| CHT-004 | coberto: avaliado e indisponível para app externo |
| CHT-006, CHT-013, UI-018, DATA-044 | coberto (3.1, 3.5) |
| DATA-041 | coberto (3.2) |
| DATA-054 | não aplicável na v1 (sem armazenamento); previsto em `ext_optional.db` |
| TAXI-029 | coberto: o grafo nunca lê cartas (doc 07) |
