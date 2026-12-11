# R11 — Cartas externas opcionais

Frente R11 · Sonnet 5.5 · data da consulta: 2026-11-16 (primeira passada: AISWEB, Navigraph, início) e 2026-12-07 (retomada: termos do Navigraph, política e página da API do AISWEB, FAA) · estado: **parcial** (ver seção 6: o Postman do AISWEB, a Política de Uso do AISWEB e as páginas da FAA não puderam ser lidos na íntegra).

Aviso de método: o WebFetch devolve um resumo/extração da página feito por um modelo pequeno, não o HTML bruto. As aspas abaixo são as que essa extração devolveu; onde o texto veio só de um trecho de resultado de busca (e não de página aberta), isso está dito. Nada foi baixado, nenhuma API foi chamada.

## 1. Resumo executivo

1. **Cartas externas não são necessárias para o ATC** (master prompt 6.4; ADR-0002; ADR-0015). A recomendação é começar por **links externos**, com visualizador embutido só onde os termos permitirem e o usuário trouxer a própria credencial. Confiança: alto.
2. **Navigraph Charts API: `INDISPONÍVEL` para este aplicativo.** A API de cartas só é concedida a aplicações "in-process" no simulador (EFB virtual). Um aplicativo Windows externo e independente fica fora. Também exige assinatura Ultimate do usuário final e proíbe guardar/cachear. Confiança: alto (restrições, página de acesso e termos concordam).
3. **AISWEB/DECEA: `ASSINATURA` (chave pessoal)** para a API; `DOCUMENTADO` que exige formulário prévio, chave pessoal e intransferível, limite de 40 requisições/min e atribuição obrigatória "Fonte: Departamento de Controle do Espaço Aéreo - DECEA". Se a API devolve cartas/PDF, isso **não pôde ser confirmado** (Postman não renderiza). Confiança: médio.
4. **AISWEB: links diretos para as páginas de cartas do portal são o caminho de menor risco** (`POSSÍVEL`, sem termos que o proíbam; a leitura da Política de Uso ficou incompleta). Confiança: médio.
5. **FAA d-TPP: `DOCUMENTADO` gratuito, ciclo de 28 dias, em PDF; domínio público segundo a FAQ da FAA** (lido apenas em trecho de busca; as páginas deram 403 ao fetch). Fonte mais permissiva das três, mas só cobre os EUA. Confiança: médio.
6. **Download e cache:** só a FAA tem base documental clara para permitir; AISWEB é ambíguo (a política, em trecho de busca, fala em armazenar dados em banco próprio para usuários com API autorizada, não verificado); Navigraph proíbe. Leitura conservadora: **cache desligado por padrão**; se ligado, só em armazenamento local separado, com validade pelo ciclo e nunca no repositório.
7. **Código público:** nenhuma das fontes trata de código aberto. Regra conservadora: o repositório nunca contém chave, senha, client secret nem carta; cada usuário informa a própria credencial, guardada fora do repositório (Windows Credential Manager/DPAPI, a decidir pela frente de segurança). Confiança: alto como regra de projeto.
8. **Arquitetura:** módulo `Optional Charts Manager` em assembly próprio, sem referência do ATC Engine ao módulo e sem referência do módulo ao banco operacional; ver seção 4. Confiança: alto (proposta).
9. **WPF/.NET 10 (ADR-0014)** não é obstáculo a um visualizador de PDF/imagem (`POSSÍVEL`: WebView2 ou renderização de PDF), mas isso não foi pesquisado em fonte oficial nesta frente; fica como teste da Fase 1+. Confiança: baixo.

## 2. Respostas às perguntas

### R11-Q01 — DECEA/AISWEB: API, autenticação, termos, exibir/armazenar

- **Resposta direta.**
  - Portal e cartas: o AISWEB se descreve como "fonte oficial para obtenção desse tipo de informações no Brasil" e lista cartas (aeródromos/TMA, rotas, visuais, PROCAR), NOTAM, ROTAER, AIP e a "API-AISWEB" [1].
  - Acesso à API: "requer a solicitação prévia por meio do preenchimento de formulário eletrônico específico" [3]. Chaves "pessoais, intransferíveis e de sua inteira responsabilidade" [3]. (O wrapper comunitário `python-aisweb` usa par chave + senha, `apiKey`/`apiPass`; não oficial [5].)
  - Limite: "um limite de 40 requisições por minuto por Chave de API"; acima disso, HTTP 429 [3].
  - Licença: não exclusiva, intransferível e revogável, sem transferência de propriedade [3]. Uso "em estrita conformidade com a legislação brasileira" [3]. "O DECEA não garante que o serviço da API será ininterrupto ou livre de erros" [3].
  - Atribuição obrigatória: "Fonte: Departamento de Controle do Espaço Aéreo - DECEA" [3].
  - Direitos sobre o site: o rodapé do AISWEB traz selo Creative Commons Atribuição 4.0 (CC BY 4.0) e link para a "Política de Uso" [1][2]. Não ficou claro se o CC BY 4.0 cobre as cartas ou só o conteúdo do site; **ambíguo, lido de forma conservadora** (tratar cartas como protegidas por atribuição e finalidade).
  - Política de Uso: o PDF de 2019 devolveu HTTP 410 e a página HTML devolveu 403 ao fetch. Um trecho de resultado de busca (não a página) diz que usuários com API autorizada "podem armazenar os dados em bancos próprios, compartilhar eletronicamente, distribuir online e apresentar de forma personalizada" e que a API "pode estar sujeita a cobrança" em certas finalidades [4]. **Não verificado no texto integral.**
  - Documentação técnica (endpoints, parâmetros, se retorna link de PDF das cartas): só existe no Postman, que não renderiza para o fetch (a página devolveu apenas o título "API AISWEB") [6]. **Sem resposta.**
- **Categoria:** API com chave `ASSINATURA` (autorização do DECEA, não assinatura paga confirmada); termos de uso `DOCUMENTADO`; retorno de cartas pela API: não resolvido.
- **Versão do simulador:** não se aplica (fonte externa).
- **Evidências:** [1][2][3][4][5][6].

### R11-Q02 — Navigraph: programa de desenvolvedores, autenticação, licenciamento, app pessoal de código público

- **Resposta direta.**
  - Programa: "Request Access" por e-mail a `dev@navigraph.com`, informando afiliação, tipo e finalidade do app, plataforma, se usa Navigation Data API e/ou Charts API, fluxos de autenticação e Redirect URI; recebe-se "Client Id and Client Secret" por e-mail após aprovação [7]. A API é gratuita ao desenvolvedor ("It's free") [8]. Autenticação: OAuth2/OIDC (PKCE, device authorization, authorization code, client credentials) [9].
  - Licença do usuário: "issues a personal, non-transferable license to use charts and navigation data to this end-user"; "There is no commercial agreement between Navigraph and a developer" [8]. Cartas de aeroportos fora dos demos (NZWN, YBBN) exigem assinatura **Ultimate** ativa; sem ela, a API devolve imagem de demonstração [10].
  - **Barreira decisiva:** "Charts API can only be granted for applications running in-process in a Flight Simulator" [7]; a Charts API "simply cannot be used in any other place than inside the simulator as a virtual EFB", com exceção de tela auxiliar que não funcione fora da rede local do simulador [11]; "cannot be physical EFBs with software which can run outside of the context of a flight simulator" [11]; e "we do not permit Charts API implementations in applications that resemble the functionality" do Navigraph Charts [11]. A página de cartas aeroportuárias repete: apps independentes fora do contexto virtual (tablet físico, desktop) "não são permitidos" [10]. Nosso aplicativo é um programa Windows externo ao processo do MSFS (ADR-0012/0014): **não se enquadra** em "in-process". Uma interpretação de "tela auxiliar em rede local" é possível mas **não é segura**; adotar a leitura conservadora (não elegível).
  - Cache: "Charts must be fetched from server when requested to be displayed by the end user"; não armazenar nem permitir acesso offline [10]. Termos (Developer Terms, seção 5.2): "Charts Data shall only be used in an online environment, during an active simulator session", com exceção de "intelligent caching" estritamente necessária [12].
  - Uso: "game-based learning in personal computer flight simulation software"; uso profissional "No"; "must only be used for flight simulation" [11]. Developer Applications podem ser distribuídas para "(i) private personal use" ou "(ii) limited commercial use" [12] (versão 1.0 de 16-dez-2021; rodapé © 2025 [12]). O uso pessoal do proprietário seria compatível em tese; o que bloqueia é a arquitetura (app externo), não o fim pessoal.
  - Código aberto / client secret em repositório público: **os termos e a FAQ não tratam do assunto** [11][12][13]. Leitura conservadora: o client secret nunca vai ao repositório; fluxo sem segredo (PKCE/device) seria preferível se a API fosse elegível.
  - A Navigation Data API (dados de navegação, não cartas) existe, mas serviria ao ATC como dado externo, o que ADR-0001/0015 proíbem; e a Navigraph afirma que não permite usar a FMS Data API para "chart-like renditions" [11]. Fora de escopo.
- **Categoria:** Charts API: `INDISPONÍVEL` para app externo; para o aplicativo, mesmo se elegível seria `ASSINATURA` (Ultimate do usuário + credenciais aprovadas).
- **Versão do simulador:** a restrição é sobre "um Flight Simulator" em geral; a documentação não distingue 2020/2024 nas páginas lidas (não verificado).
- **Evidências:** [7][8][9][10][11][12][13].

### R11-Q03 — FAA e outras fontes

- **FAA.** Digital Terminal Procedures Publication (d-TPP) e diagramas de aeródromo: "electronic version of the printed ... Terminal Procedures Publication", em PDF, publicada a cada 28 dias; conjunto completo gratuito para download; edições corrente e seguinte disponíveis 20 dias antes da vigência [14][15] (trechos de busca; as páginas devolveram 403 ao fetch). A FAQ da FAA diz que "All digital products published by the FAA are in the public domain and are not copyright protected. Therefore, a written release or credit is not required to incorporate them into your own digital products", e recomenda assessoria jurídica antes de comercializar [16] (trecho de busca). Existe "FAA DATA DISCLAIMER" (limita responsabilidade da FAA) que **não foi lido** [17]. O catálogo de dados da FAA lista a licença do conjunto como "not specified" [15]. Há alertas de segurança de correções do d-TPP [16]. Cobre só aeródromos dos EUA.
- **Outras fontes.** Buscado "Chartfox" (termos de API para simulação): **nada encontrado**; não avaliado. SkyVector, VATSIM/IVAO charts, Aerofly e fontes de outros países (por exemplo, NAV Canada, Reino Unido) **não foram pesquisados** nesta passada. Para o Brasil, o AISWEB é a fonte oficial; DECEA publica cartas do eAIP em páginas próprias (por exemplo, `GEN 3.2` do eAIP; a URL testada devolveu 404 e o ciclo vigente em 2026-12 não foi confirmado) [1].
- **Categoria:** FAA `DOCUMENTADO` (gratuidade e ciclo) / domínio público segundo FAQ (trecho de busca); demais: não resolvido.
- **Evidências:** [14][15][16][17].

### R11-Q04 — Só links × visualizador embutido × download e cache

Veredicto por fonte (e condições). "Exibir" = mostrar no aplicativo; "linkar" = abrir no navegador padrão do usuário; "armazenar" = guardar cópia local.

| Fonte | Linkar | Exibir embutido | Armazenar/cache | Condições |
|---|---|---|---|---|
| **AISWEB/DECEA** | **Permitido na prática** (`POSSÍVEL`; links públicos do portal; nenhuma restrição a links encontrada) | **Condicional** (`ASSINATURA`): exige chave pessoal solicitada pelo próprio usuário, atribuição "Fonte: Departamento de Controle do Espaço Aéreo - DECEA", respeitar 40 req/min; se a API devolve a carta: **não confirmado** | **Ambíguo**: trecho de busca sugere permitido a usuário de API autorizada; texto integral não lido. Conservador: cache opcional, local, curto, desligado por padrão | Chave nunca no repositório; licença "intransferível e revogável"; sem garantia de disponibilidade |
| **Navigraph** | Link para o site/aplicativo do Navigraph: sem restrição encontrada (não é uso da API) | **`INDISPONÍVEL`** (Charts API só in-process no simulador) | **`INDISPONÍVEL`** (proibido guardar/cachear/offline) | Mesmo se elegível: Ultimate do usuário, credenciais aprovadas |
| **FAA d-TPP** | Permitido | Permitido (`DOCUMENTADO` como domínio público, segundo FAQ em trecho de busca) | Permitido pela FAQ; invalida ao fim do ciclo de 28 dias | Disclaimer da FAA não lido; cobre só EUA; checar alertas de segurança; ainda assim **não** versionar PDFs no repositório |

Comparação das três modalidades (proposta de arquitetura em 3):

| Critério | Só links externos | Visualizador embutido | Download + cache |
|---|---|---|---|
| Complexidade | Mínima | Média (credencial, PDF/imagem, rede) | Alta (ciclo, expiração, armazenamento) |
| Risco de termos | Baixo | Médio (AISWEB) / bloqueado (Navigraph) | Alto (Navigraph proíbe; AISWEB ambíguo) |
| Atende o ADR-0002 (desativável, isolado) | Sim, trivialmente | Sim, com módulo isolado | Sim, com armazenamento separado |
| Valor ao piloto | Médio (sai do app; usuário já planeja usar tablet, master prompt 6.4) | Alto | Alto offline, mas "offline" é justamente o que Navigraph proíbe |
| Facilidade para o Opus 5.5 implementar | Muito alta | Média | Baixa |

### R11-Q05 — Como mostrar fonte/ciclo/natureza externa e garantir isolamento

Ver seções 3 e 4. Resumo: cada carta exibida leva um selo fixo na interface com **fonte**, **ciclo/data de vigência** (ciclo AIRAC de 28 dias nas cartas Navigraph/FAA [10][14]; AISWEB tem calendário AIRAC em Publicações [1]) e a frase "Carta externa, não faz parte do cenário do MSFS; não é usada pelo ATC". Isolamento por assembly, banco/pasta, tipos e API interna separados, com teste automático de dependências.

## 3. Alternativas comparadas e recomendação

| Decisão em aberto | Opção | Complexidade | Confiabilidade | Custo | Manutenção | Dependências/riscos | Facilidade p/ Opus 5.5 |
|---|---|---|---|---|---|---|---|
| Forma do recurso | A. Só links (AISWEB, FAA, eAIP) | Muito baixa | Alta (depende do site de terceiros) | Zero | Baixa (URLs mudam) | Link quebrar | Muito alta |
| | B. Visualizador FAA (PDF direto) | Média | Média | Zero | Média | URL/ciclo da FAA; disclaimer não lido | Média |
| | C. Visualizador AISWEB via API | Média-alta | Média (40 req/min, sem garantia) | Chave pessoal; possível cobrança | Média | Docs da API não lidas; chave do usuário | Média-baixa |
| | D. Navigraph Charts API | n/a | n/a | Ultimate | n/a | `INDISPONÍVEL` para app externo | n/a |
| | E. Cache local de cartas | Alta | Média | Disco | Alta | Proibido (Navigraph), ambíguo (AISWEB) | Baixa |

**Recomendação (proposta):** implementar **A (só links)** como entrega mínima; considerar **B** (FAA) como segunda etapa, e **C** (AISWEB) só depois de ler a documentação da API e a Política de Uso integral (ver seção 6) e com chave do próprio usuário. **Não** implementar D nem E (cache desligado por padrão e não implementado na primeira versão). O recurso é desligado por padrão; ativá-lo é decisão explícita do usuário. Navigraph: orientar o usuário a usar o próprio aplicativo Navigraph em tablet/outro dispositivo, como o master prompt já prevê. O visualizador (B/C) em WPF/.NET 10 é `POSSÍVEL`; a escolha técnica (WebView2 × renderizador de PDF) fica para a frente de UI e para um teste na Fase 1+.

## 4. Propostas de contratos e interfaces (PROPOSTA)

Isolamento arquitetural (respeita ADR-0001, ADR-0002, ADR-0015):

1. **Assembly próprio** `Atc.OptionalCharts` (módulo `Optional Charts Manager`). Regras de dependência: o ATC Engine, ATC Agent, PM Agent, Taxiway Graph Engine, Simulator Database Manager e os demais módulos operacionais **não referenciam** esse assembly; ele **não referencia** o assembly do banco operacional. A única ligação é na camada de composição/UI, via interface `IChartsFeature` registrada só se o recurso estiver ativo (flag em configuração, desligada por padrão). Com o recurso desligado, o assembly nem é carregado.
2. **Teste de arquitetura** (por exemplo, verificação de referências de assembly e de namespaces na CI): falha se qualquer assembly operacional referenciar `Atc.OptionalCharts` ou se este referenciar tipos operacionais. Também falha se `Atc.OptionalCharts` referenciar o `ISimConnectBridge`.
3. **Tipos separados:** `ExternalChartRef`, `ExternalChartSource`, nunca `Runway`, `Frequency`, `Procedure` etc. do domínio operacional. Nenhum tipo de carta tem conversão para tipos operacionais. Não há leitura de texto de carta por IA para extrair frequências, pistas ou procedimentos.
4. **Fluxo de dados só de ida:** o módulo pode **receber** do núcleo apenas o identificador ICAO do aeroporto atual/escolhido (string), como chave de consulta. Nada volta. O usuário pode digitar o ICAO manualmente. O ATC nunca consulta o módulo (ADR-0015: procedimento ausente no simulador = "unable" ou vetor).
5. **Armazenamento separado:** credenciais (chave AISWEB) em armazenamento seguro do Windows, fora do repositório; qualquer cache em pasta própria `<AppData>/OptionalCharts/` (marcador, não caminho real), com arquivo/banco distinto do banco operacional; apagável por um botão "limpar cartas externas". Sem cache na versão A.
6. **Registro:** log de cada consulta externa (fonte, ICAO, data), sem dados pessoais, separado do log operacional. Respeitar 40 req/min do AISWEB (limitador local).

Esquema ilustrativo:

```json
{
  "ExternalChartRef": {
    "source": "AISWEB | FAA_DTPP | LINK_ONLY",
    "icao": "SBGR",
    "title": "string",
    "url": "https://... (link do portal oficial)",
    "cycleOrEffectiveDate": "string|null",
    "retrievedAt": "ISO-8601",
    "attribution": "Fonte: Departamento de Controle do Espaço Aéreo - DECEA",
    "disclaimer": "Carta externa; não faz parte do cenário do MSFS; não usada pelo ATC"
  }
}
```

Códigos de erro propostos: `CHARTS_DISABLED`, `CHARTS_NO_CREDENTIAL`, `CHARTS_RATE_LIMITED` (HTTP 429), `CHARTS_SOURCE_UNAVAILABLE`, `CHARTS_NOT_ELIGIBLE` (Navigraph). Erros do módulo nunca afetam o ATC.

Interface: o selo de fonte/ciclo/natureza externa é obrigatório e fixo no cabeçalho do painel de cartas (não pode ser ocultado), com cor/ícone distinto das telas operacionais; mostrar atribuição exigida pelo AISWEB.

## 5. Observações sobre os requisitos

- Master prompt 6.4 e a seção 4.1 (ATC-012, SID confirmada por fonte externa) foram resolvidos pelo ADR-0015: carta externa só é exibida ao piloto.
- "Visualização opcional ou links" (6.4) é atendido pela opção A sem risco contratual; visualizador embutido exige credencial do usuário e leitura de termos pendentes.
- Requisitos derivados sugeridos: (a) recurso desligado por padrão; (b) nenhuma credencial ou carta no repositório (CLAUDE.md, seção Repositório público); (c) teste de arquitetura de dependência; (d) selo de fonte/ciclo/natureza externa obrigatório; (e) limitador local de requisições (AISWEB).
- A premissa de "app pessoal de código público" não é tratada por nenhum termo lido; deve ser perguntada aos provedores (DECEA e Navigraph) se o proprietário quiser um visualizador.

## 6. Riscos, incertezas e o que não foi verificado

- **Postman do AISWEB** (`documenter.getpostman.com/view/7201070/SzKQyg3H`): abriu só com o título; endpoints, parâmetros e se há retorno de PDF/link de cartas **não verificados**.
- **Política de Uso do AISWEB**: o PDF de 2019 devolveu **410**, a página `ajuda.decea.mil.br/artigos/poltica-de-uso-aisweb` e as páginas de ajuda da API devolveram **403** ao fetch. Só há trecho de busca (armazenar/compartilhar/distribuir; cobrança em certas finalidades). Texto integral e data de vigência **não lidos**. A página da API do portal (`aisweb.decea.mil.br/?i=publicacoes&p=api`) foi lida e é a fonte das condições citadas [3].
- **FAA:** páginas do d-TPP, FAQ, disclaimer e AIP GEN 3.2 devolveram **403**; as afirmações vêm de trechos de resultados de busca. A página de d-TPP não foi lida; o Disclaimer **não** foi lido.
- **Navigraph:** a página de FAQ e a de cartas não cobrem código aberto nem segredo de cliente; o texto dos Developer Terms foi lido via extração (seções 3.1, 5.2, 7.3, 10.1, 13.4), não integralmente. Não foi verificada diferença para MSFS 2020 × 2024.
- Qual carta o DECEA exibe, em que ciclo, e se o CC BY 4.0 do rodapé abrange as cartas: **não resolvido**.
- Fontes alternativas (Chartfox, SkyVector, redes de simulação online, outros países): não avaliadas.
- Visualizador em WPF/.NET 10 (WebView2/PDF): não pesquisado; depende de teste.
- Cálculo de custo da API do AISWEB: texto diz que "pode estar sujeita a cobrança" (trecho de busca); condições não lidas.
- Nada que dependa do simulador real foi tratado nesta frente.

## 7. Fontes

1. AISWEB — Informações Aeronáuticas do Brasil (página inicial) · https://aisweb.decea.mil.br/ (e https://ais.decea.mil.br/) · 2026-11-16 e 2026-12-07 · oficial.
2. Rodapé do AISWEB: Política de Uso e selo CC BY 4.0 · https://aisweb.decea.mil.br/ (links `https://ajuda.decea.mil.br/artigos/poltica-de-uso-aisweb`, `http://creativecommons.org/licenses/by/4.0/`) · 2026-12-07 · oficial. Página da política: HTTP 403 ao fetch.
3. API-AISWEB — API para Desenvolvedores (DECEA) · https://aisweb.decea.mil.br/?i=publicacoes&p=api · 2026-12-07 · oficial.
4. Política de Uso do AISWEB (trecho em resultado de busca; PDF: https://ajuda.decea.mil.br/app/uploads/2019/04/Pol%C3%ADtica-de-Uso-POR.pdf, HTTP 410) · 2026-12-07 · oficial, não lido na íntegra.
5. python-aisweb (wrapper não oficial) · https://gh.hhj520.top/dudmz/python-aisweb · 2026-11-16 (trecho de busca) · repositório.
6. API AISWEB (Postman) · https://documenter.getpostman.com/view/7201070/SzKQyg3H · 2026-11-16 · oficial, sem conteúdo renderizado.
7. Navigraph — Request Access · https://developers.navigraph.com/docs/request-access · 2026-12-07 · oficial.
8. Navigraph — Navigraph Model · https://developers.navigraph.com/docs/general/navigraph-model · 2026-12-07 · oficial.
9. Navigraph Developer Portal (página inicial) · https://developers.navigraph.com/ · 2026-11-16 · oficial.
10. Navigraph — Airport Charts · https://developers.navigraph.com/docs/charts/airport-charts · 2026-12-07 · oficial. (Introdução das cartas: https://developers.navigraph.com/docs/charts/introduction · 2026-11-16.)
11. Navigraph — Restrictions · https://developers.navigraph.com/docs/general/restrictions · 2026-12-07 · oficial. (A URL `/docs/restrictions` deu 404.)
12. Navigraph — Developer Terms of Service · https://developers.navigraph.com/docs/developer-terms-of-service · 2026-12-07 · oficial.
13. Navigraph — FAQ · https://developers.navigraph.com/docs/general/faq · 2026-12-07 · oficial.
14. FAA — Digital Terminal Procedures Publication (d-TPP) · https://www.faa.gov/air_traffic/flight_info/aeronav/digital_products/dtpp/ · 2026-12-07 · oficial (trecho de busca; fetch 403).
15. FAA — catálogo de produtos digitais d-TPP e dataset · https://www.faa.gov/air_traffic/flight_info/aeronav/productcatalog/DigitalProducts/dtpp/ e https://catalog.data.faa.gov/dataset/terminal-procedures-publicationairport-diagrams---aeronautical-information-services-digita · 2026-12-07 · oficial (trecho de busca; fetch 403).
16. FAA — Aeronav FAQ e Safety Alerts · https://www.faa.gov/air_traffic/flight_info/aeronav/faq · 2026-12-07 · oficial (trecho de busca; fetch 403).
17. FAA — Data Disclaimer · https://www.faa.gov/air_traffic/flight_info/aeronav/FAA_DATA_DISCLAIMER/ · 2026-12-07 · oficial, não lido (fetch 403).
