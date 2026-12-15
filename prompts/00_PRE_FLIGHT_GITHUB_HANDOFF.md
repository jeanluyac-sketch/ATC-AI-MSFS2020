00 — PRE-FLIGHT: CONFIGURAÇÃO DO GITHUB E CONTINUIDADE ENTRE CONTAS
Objetivo deste documento
Este documento deve ser executado antes do `MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`.
O projeto será iniciado em uma conta Claude diferente da conta que continuará o desenvolvimento. A primeira conta será usada apenas para iniciar a arquitetura, organizar a documentação e concluir uma etapa inicial. Depois, outra conta Claude assumirá o trabalho. O GitHub será o ponto permanente de continuidade entre essas sessões e contas.
O repositório GitHub é a fonte oficial e persistente do projeto. Conversas, sessões, limites de uso e memórias de uma conta Claude não devem ser tratados como armazenamento do projeto.
O repositório oficial do projeto é público e pertence à conta `jeanluyac-sketch`: https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020. A pessoa que executará o Fable fará login somente na própria conta GitHub no computador dela. O proprietário não fará login nesse computador. Para publicar alterações, a executora precisa ter aceitado um convite de colaboradora com permissão Write no repositório. A propriedade continuará sendo do usuário; a conta da executora será apenas a identidade autorizada para trabalhar nele. Todo conteúdo publicado deve ser tratado como público.
---
1. ORIENTAÇÃO DE EXECUÇÃO
Atue como responsável pela preparação inicial do repositório e pela continuidade técnica do projeto.
Antes de executar o master prompt, prepare a estrutura GitHub, os arquivos de governança, as instruções permanentes para os agentes e os mecanismos de handoff. Não comece a implementar o aplicativo nesta etapa.
O projeto será desenvolvido em etapas, com possibilidade de delegar tarefas a agentes Claude Opus 5.5 e Claude Sonnet 5.5. O agente principal deve preservar a arquitetura geral, revisar os resultados dos demais agentes e registrar as decisões no próprio repositório. Utilize a skill Ponytail, do repositório oficial `DietrichGebert/ponytail`, como orientação de engenharia para evitar implementação exagerada, dependências desnecessárias e abstrações prematuras, sem reduzir o escopo funcional solicitado. As instruções de instalação, verificação e uso estão na seção 9 deste documento.
Não presuma que o histórico desta conversa estará disponível à próxima conta. Tudo o que for essencial para compreender o projeto, saber o que foi concluído e continuar o trabalho deve ser registrado em arquivos versionados.
2. MODELO DE CONTINUIDADE ENTRE CONTAS
O fluxo pretendido é:
O repositório já foi escolhido pelo proprietário e é `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020`. Ele é público e pertence à conta `jeanluyac-sketch`. Não crie outro repositório nem altere sua visibilidade.
A pessoa que executará o Fable fará login na própria conta GitHub. O proprietário deverá adicioná-la previamente como colaboradora com permissão Write (ou superior, se indispensável) nas configurações do repositório.
A conta Claude que iniciará o projeto conecta-se ao GitHub por meio da conta colaboradora da executora, usando a integração oficial com GitHub/Claude Code Cloud, quando disponível.
Essa conta executa este documento e, em seguida, recebe o master prompt do projeto.
O trabalho é realizado em uma branch de trabalho, com commits claros e verificáveis.
Ao concluir a etapa inicial, o agente publica as alterações no GitHub e abre um Pull Request para revisão. Se o ambiente não suportar Pull Request, deve fazer push para uma branch remota e registrar exatamente o nome da branch e o commit.
O proprietário revisa e integra o trabalho na branch principal (`main`) quando estiver satisfeito.
Quando a outra conta Claude assumir, ela se conecta ao mesmo repositório com uma conta que tenha permissão de escrita, sincroniza a versão mais recente e continua a partir dos arquivos de status e handoff.
Não dependa de compartilhar a conversa entre as contas. O repositório deve conter o contexto necessário para a continuidade.
3. PROPRIEDADE, IDENTIDADE E PREMISSAS SOBRE O GITHUB
O repositório oficial e único deste projeto é:
URL: `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020`
Proprietário GitHub: `jeanluyac-sketch` (conta do usuário que solicitou o projeto)
Visibilidade: pública
Conta que executará o Fable: a conta GitHub pessoal da pessoa que está executando o trabalho no computador dela; o usuário não fará login na própria conta nesse computador.
A propriedade do repositório e a identidade usada para publicar commits são coisas diferentes. A conta da executora não será proprietária do projeto: ela atuará como colaboradora autorizada no repositório pertencente a `jeanluyac-sketch`.
Regras obrigatórias:
Utilize exclusivamente o repositório `jeanluyac-sketch/ATC-AI-MSFS2020`. Não crie uma cópia, fork ou repositório alternativo como destino oficial, salvo autorização expressa do proprietário.
Não altere o proprietário nem a visibilidade do repositório.
O repositório é público: qualquer pessoa pode visualizar e copiar o conteúdo publicado. Trate todo commit e histórico publicado como informação pública e potencialmente permanente, mesmo que um arquivo seja posteriormente apagado.
A pessoa que executará o Fable fará login somente na própria conta GitHub. O usuário não fornecerá sua senha, sessão, token ou autenticação pessoal no computador dela.
Antes do início, o proprietário deverá adicionar o nome de usuário GitHub da executora em Settings → Collaborators (ou seção equivalente) e conceder permissão Write. Não adivinhe o nome de usuário da executora; solicite-o ao proprietário caso ainda não tenha sido adicionado.
A executora deverá autenticar Claude Code/GitHub App/CLI com a própria conta GitHub. O fato de o repositório ser público permite leitura, mas não concede permissão de escrita. Sem convite aceito e permissão Write, não será possível publicar branches ou commits.
Confirme que a conta autenticada é a conta da executora autorizada e que ela tem acesso de escrita ao repositório correto. Não exija que essa conta seja `jeanluyac-sketch`.
Confirme o remoto `origin` exatamente como `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020` (ou URL SSH equivalente para o mesmo repositório) antes de qualquer push.
Não faça push direto para `main`; trabalhe em branch e abra Pull Request para revisão do proprietário.
Não adicione outras pessoas como colaboradoras, não altere permissões nem configurações de segurança sem autorização expressa do proprietário.
Não solicite nem armazene senhas, Personal Access Tokens, cookies, códigos de autenticação ou credenciais em arquivos do projeto.
Utilize o fluxo oficial de autorização OAuth/GitHub App oferecido pelo ambiente Claude, quando disponível.
Ao autorizar o Claude GitHub App, conceda acesso somente ao repositório deste projeto, se a interface permitir escolher repositórios específicos.
Não faça push de chaves de API, tokens, arquivos `.env`, dados pessoais, logs sensíveis, conteúdo licenciado do Microsoft Flight Simulator ou qualquer material que o proprietário não queira tornar público.
3.1. Verificação obrigatória da identidade e das permissões
Antes de criar, clonar, configurar ou enviar qualquer arquivo:
Verifique qual conta GitHub está autenticada no mecanismo que será usado para publicar (GitHub App/conector, `gh` CLI ou autenticação Git).
Quando as ferramentas estiverem disponíveis, confirme a conta por um método oficial, por exemplo `gh auth status` e `gh api user --jq .login`. Não presuma que a autenticação do navegador, do GitHub App e da CLI são a mesma sessão.
Confirme que o login retornado é o da executora e não o do proprietário `jeanluyac-sketch` nem o de outra pessoa não autorizada.
Confirme que a executora aceitou o convite e possui permissão de escrita no repositório `jeanluyac-sketch/ATC-AI-MSFS2020`.
Confirme que o repositório existe e que o remoto `origin` aponta para o endereço correto.
Registre em `docs/PROJECT_IDENTITY.md` separadamente: proprietário (`jeanluyac-sketch`), URL e visibilidade pública do repositório, login da executora autenticada, tipo de permissão verificada e data da verificação. Não registre tokens ou dados de sessão.
Se a conta da executora não tiver permissão de escrita, pare antes de tentar publicar. Informe ao proprietário que ele precisa adicionar o login GitHub correto em Settings → Collaborators e conceder Write; a executora deve aceitar o convite. Não peça ao usuário para entrar na própria conta no computador dela e não use credenciais de terceiros como substituto.
3.2. Consequências de um repositório público
Como o repositório é público:
Todo código, documentação, prompts, nomes de branches, commits, issues e Pull Requests publicados poderão ser vistos por terceiros.
Não inclua dados de voo pessoais, identificadores, logs de sessões, caminhos locais que revelem informações privadas, screenshots, gravações de voz ou dados operacionais da instalação sem autorização explícita.
Não inclua arquivos extraídos do MSFS, conteúdo de addons, cartas aeronáuticas protegidas, bases de dados de terceiros ou outros materiais cuja licença não permita redistribuição pública.
Não inclua segredos nem mesmo temporariamente. Apagar um segredo em commit posterior não o remove do histórico; se ocorrer exposição, interrompa o trabalho, avise o proprietário e trate a credencial como comprometida, providenciando sua revogação/rotação.
Use `.gitignore` e verificações de segredo antes de cada commit/push. Placeholders e exemplos sintéticos são permitidos; valores reais não.
O arquivo `LICENSE-STATUS.md` deve registrar que a licença do projeto ainda precisa ser decidida pelo proprietário. Não escolha ou adicione uma licença automaticamente: um repositório público não significa que o código esteja automaticamente sob licença open source permissiva.
4. ATENÇÃO: INTEGRAÇÃO DE LEITURA NÃO É A MESMA COISA QUE AMBIENTE DE DESENVOLVIMENTO
Antes de executar qualquer alteração, identifique qual integração está disponível nesta sessão.
Há uma diferença importante:
A integração GitHub usada apenas para adicionar arquivos a um chat/projeto pode servir para consultar e sincronizar conteúdo, mas não deve ser presumida como mecanismo de escrita, commit ou push.
Uma sessão Claude Code Cloud iniciada a partir do Claude Desktop ou de `claude.ai/code`, conectada a um repositório GitHub, é o fluxo apropriado para trabalhar no código: ela clona o repositório em um ambiente isolado, pode editar arquivos, executar comandos e testes, publicar uma branch e preparar um Pull Request.
Uma sessão local do Claude Code também pode trabalhar com Git, desde que o repositório esteja clonado e a autenticação GitHub esteja configurada.
Limitação importante do ambiente Cloud: a sessão executada em uma máquina virtual isolada não deve ser tratada como se estivesse rodando no PC do proprietário. Ela não terá acesso automático à instalação local do MSFS 2020, aos addons instalados, aos dispositivos de áudio ou ao simulador em execução. Use o ambiente Cloud para pesquisa, documentação, arquitetura, implementação que não dependa do simulador local e testes automatizados/mocks. Reserve os testes reais de SimConnect, leitura dos cenários instalados, áudio e integração com o cockpit para uma sessão local no computador que possui o MSFS. Não copie os pacotes do simulador para o GitHub ou para a VM Cloud apenas para contornar essa limitação.
Confirme qual desses modos está realmente disponível. Não declare que o repositório foi atualizado sem verificar que os commits ou a branch aparecem no GitHub.
5. PREPARAÇÃO MANUAL QUE O PROPRIETÁRIO DEVE FAZER
Antes de iniciar a sessão em que o Fable trabalhará — no computador da executora e autenticado pela conta GitHub dela — o proprietário deverá:
Confirmar que o repositório `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020` está disponível e pertence à conta `jeanluyac-sketch`.
Abrir as configurações desse repositório em sua própria sessão/dispositivo e acessar Settings → Collaborators (ou seção equivalente).
Adicionar o nome de usuário GitHub exato da executora como colaboradora e conceder permissão Write. O nome de usuário deve ser confirmado, não adivinhado.
Solicitar que a executora aceite o convite usando a própria conta GitHub.
Confirmar que o repositório continua público e que não houve alteração de propriedade ou configurações não pretendidas.
No computador em que o Fable será executado, a executora deverá:
Abrir o navegador e entrar somente na própria conta GitHub.
Na conta Claude que executará o primeiro trabalho, iniciar o fluxo Claude Code Cloud e conectar o GitHub com essa mesma conta colaboradora.
Autorizar a aplicação apenas para o repositório `ATC-AI-MSFS2020`, se houver essa opção.
Confirmar que o repositório aparece como selecionável e que a conta tem capacidade de criar branches e publicar alterações.
Antes de qualquer publicação, confirmar a identidade autenticada e as permissões conforme a seção 3.1.
O proprietário não deve fazer login na própria conta GitHub no computador da executora e não deve compartilhar senha, token, cookies ou códigos 2FA. O repositório ser público não dispensa a autorização de escrita: acesso público normalmente permite leitura, enquanto push exige permissão concedida pelo proprietário.
Se a executora ainda não tiver aceitado o convite ou a integração não tiver permissão de escrita, o agente deve parar e explicar a ação manual necessária. Não peça ao proprietário para colar token no chat.
Se o usuário optar por usar Claude Code local em vez de uma sessão Cloud, a executora deverá clonar o mesmo repositório com a própria conta autorizada e verificar a autenticação por `gh auth status` ou operação Git equivalente antes de começar.
6. ESTRUTURA INICIAL DO REPOSITÓRIO
Crie uma estrutura limpa, pequena e extensível. Adapte os nomes se houver uma justificativa técnica, mas mantenha a finalidade de cada área.
```text
msfs2020-atc-ai/
├── README.md
├── CLAUDE.md
├── .gitignore
├── .gitattributes
├── CHANGELOG.md
├── LICENSE-STATUS.md
├── prompts/
│   ├── MASTER_PROMPT_ATC_MSFS2020_REVISADO.md
│   └── 00_PRE_FLIGHT_GITHUB_HANDOFF.md
├── docs/
│   ├── 00_MASTER_PROJECT.md
│   ├── STATUS.md
│   ├── HANDOFF.md
│   ├── REQUIREMENTS_TRACEABILITY.md
│   ├── ARCHITECTURAL_DECISIONS.md
│   ├── RISKS_AND_OPEN_QUESTIONS.md
│   ├── PROJECT_IDENTITY.md
│   ├── research/
│   ├── architecture/
│   ├── implementation/
│   └── testing/
├── src/
│   └── .gitkeep
├── tests/
│   └── .gitkeep
├── tools/
│   └── .gitkeep
└── local-data/
    └── .gitkeep
```
Não crie código de aplicação nesta etapa. Diretórios de código podem permanecer vazios até que a arquitetura e a primeira fase de implementação sejam aprovadas.
O arquivo `MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` deverá conter o master prompt completo fornecido pelo proprietário. Não o resuma nem reescreva. Se o arquivo ainda não tiver sido disponibilizado como anexo ou conteúdo, solicite-o; não reconstrua o texto de memória.
7. REGRAS DE PROTEÇÃO DE DADOS E `.gitignore`
Crie um `.gitignore` apropriado para Windows, .NET, ferramentas de desenvolvimento e dados locais do MSFS. No mínimo, exclua:
`.env`, `.env.*`, arquivos de credenciais e tokens (mantendo somente um eventual `.env.example` sem segredos).
`bin/`, `obj/`, `.vs/`, `.idea/`, caches e arquivos temporários.
Logs locais e dumps.
Bancos de dados operacionais gerados a partir da instalação do simulador.
Exportações dos pacotes e cenários instalados do MSFS.
Conteúdo de `local-data/` que seja específico da instalação pessoal do usuário.
Cartas aeronáuticas baixadas e arquivos cuja redistribuição não esteja autorizada.
Arquivos grandes de addons, aeronaves, texturas e pacotes do simulador.
Use exceções explícitas para permitir a inclusão de arquivos de exemplo sintéticos, pequenos e legalmente redistribuíveis destinados a testes.
O repositório deverá conter o código do extrator e os esquemas de dados, não uma cópia dos pacotes do MSFS nem, por padrão, o banco de dados extraído da instalação pessoal. A base operacional gerada deverá permanecer local, salvo se uma análise de licença demonstrar que determinado conteúdo pode ser compartilhado.
Crie também um `.env.example` somente quando houver necessidade, com nomes de variáveis e valores fictícios/placeholder. Nunca inclua credenciais reais.
8. ARQUIVOS DE GOVERNANÇA OBRIGATÓRIOS
8.1. `CLAUDE.md`
Crie instruções permanentes para qualquer agente Claude que trabalhar no repositório. Inclua:
Resumo do produto.
Prioridade absoluta dos dados do próprio MSFS 2020 como fonte de verdade operacional.
Separação entre dados operacionais do simulador e cartas/fontes externas opcionais.
Princípio de que IA não pode inventar frequências, taxiways, pistas, procedimentos ou autorizações.
Arquitetura modular e motor operacional determinístico.
Regra de não iniciar funcionalidades fora da fase aprovada.
Obrigação de ler `docs/STATUS.md`, `docs/HANDOFF.md` e os documentos relevantes antes de trabalhar.
Obrigação de manter documentação, testes e rastreabilidade atualizados.
Obrigação de revisar alterações, executar testes e registrar limitações.
Proibição de commitar segredos, conteúdo licenciado ou dados privados da instalação do simulador.
Regras de uso de agentes: tarefas delimitadas, contratos explícitos, revisão pelo agente principal e integração consistente.
Ponytail é a skill de código preferida do projeto; verificar sua origem oficial, instalação e ativação no modo `full` em cada ambiente Claude Code compatível.
Aplicar a orientação de código pragmático da Ponytail: menor implementação completa e correta, evitando dependências e abstrações desnecessárias, sem remover requisitos funcionais explícitos.
Registrar no `docs/STATUS.md` e no `docs/HANDOFF.md` a versão/revisão da Ponytail e o método de instalação ou carregamento usado, incluindo qualquer limitação do ambiente.
Identidade do repositório: manter registrada em `docs/PROJECT_IDENTITY.md` a conta GitHub proprietária confirmada e a URL remota exata, sem credenciais.
Não invente decisões arquiteturais que ainda não foram tomadas. Marque-as como pendentes.
8.2. `README.md`
Explique o objetivo do projeto, seu estado atual, a estrutura de pastas, os documentos principais e como um novo agente deve começar a trabalhar. Informe claramente que o repositório é público e não deve conter segredos, dados pessoais, arquivos locais do simulador ou conteúdo sem permissão de redistribuição.
8.3. `docs/STATUS.md`
Este arquivo é o painel de estado do projeto. Deve ser atualizado ao final de cada etapa. Inclua:
Fase atual.
Objetivo da fase.
O que foi concluído.
O que não foi concluído.
Decisões aprovadas.
Decisões pendentes.
Bloqueios.
Testes executados e resultados.
Branch e commit que contêm o estado descrito.
Próxima tarefa recomendada.
8.4. `docs/HANDOFF.md`
Este arquivo deve permitir que uma nova conta Claude continue o projeto sem depender do histórico da sessão anterior. Inclua:
Contexto essencial do projeto.
Leitura obrigatória antes de começar.
Estado exato do trabalho.
Arquivos importantes criados ou modificados.
Decisões e justificativas.
Pendências e riscos.
Próxima tarefa concreta.
Instruções para atualizar o repositório antes de trabalhar.
Instruções para registrar commits, Pull Requests e novos handoffs.
8.5. `docs/ARCHITECTURAL_DECISIONS.md`
Mantenha um registro de decisões em formato ADR ou tabela equivalente. Cada decisão deve ter identificador, estado (proposta/aprovada/rejeitada), contexto, alternativas, decisão, justificativa e consequências.
8.6. `docs/RISKS_AND_OPEN_QUESTIONS.md`
Registre incertezas técnicas, riscos, perguntas não resolvidas, dependências externas e questões de licenciamento. Não apresente itens não verificados como fatos.
8.7. `docs/PROJECT_IDENTITY.md`
Registre a identidade do projeto no GitHub: login da conta proprietária (`jeanluyac-sketch`), login da executora autenticada, nome do repositório, URL remota, visibilidade pública confirmada, permissão Write da executora, data da verificação e método de autenticação (GitHub App/conector, `gh` CLI ou Git). Não inclua tokens, cookies, senhas, códigos 2FA ou dados de sessão. Se algum campo não puder ser verificado, marque-o como pendente em vez de inventá-lo.
9. SKILL OBRIGATÓRIA: PONYTAIL
Utilize a skill Ponytail, do repositório oficial:
https://github.com/DietrichGebert/ponytail
É essa implementação específica que o usuário está solicitando. Não substitua por outra skill de nome parecido, fork ou cópia de procedência desconhecida.
A finalidade é orientar o agente a trabalhar como um desenvolvedor sênior pragmático: resolver o problema com a menor implementação completa e correta, reutilizando o que já existe e evitando código, dependências, camadas, abstrações e configurações desnecessárias.
9.1. Instalação e verificação
Antes de iniciar qualquer tarefa de implementação:
Verifique se Ponytail já está instalada e disponível no ambiente Claude Code/Claude Desktop utilizado pelo Fable.
Se estiver instalada, confirme que a origem é `DietrichGebert/ponytail` e leia as instruções da skill.
Se não estiver instalada, consulte o README e as instruções oficiais atuais do repositório e escolha o método compatível com o host disponível.
Para Claude Code, o README oficial atualmente documenta o fluxo de marketplace em dois comandos separados:
```text
   /plugin marketplace add DietrichGebert/ponytail
   /plugin install ponytail@ponytail
   ```
Depois da instalação, inicie uma sessão compatível, invoque `/ponytail full` e confirme que o modo está ativo.
Se o ambiente Cloud/Desktop não oferecer suporte ao marketplace/plugin, não finja que a skill foi ativada. Utilize o adaptador oficial recomendado pelo projeto para agentes que não suportam o plugin — por exemplo, o `AGENTS.md` ou o `SKILL.md` original do repositório — desde que possa verificar sua origem e integridade. Registre no `docs/STATUS.md` qual método foi utilizado.
Não instale forks, pacotes de terceiros ou executáveis não indicados pelo repositório oficial.
Consulte a documentação oficial mais recente antes de executar comandos, pois os métodos e requisitos podem mudar:
https://github.com/DietrichGebert/ponytail
9.2. Modo de utilização
Use Ponytail no nível `full` como padrão durante as tarefas de implementação e revisão de código.
O objetivo é:
Examinar o código e a arquitetura existentes antes de criar novos arquivos ou abstrações.
Preferir recursos nativos do Windows, .NET, SDKs e dependências já existentes quando forem adequados.
Evitar bibliotecas adicionais quando poucas linhas de código confiável resolverem o problema.
Evitar arquitetura especulativa, generalizações prematuras, camadas sem necessidade e funcionalidades não solicitadas.
Fazer a menor alteração que resolva integralmente a tarefa.
Incluir validação, tratamento de erros e testes quando a lógica nova justificar.
Revisar efeitos colaterais sobre chamadas, interfaces, configurações, testes e dados existentes.
Registrar simplificações deliberadas e riscos conhecidos.
Poderá utilizar os comandos oficiais de revisão da skill, como `/ponytail-review` e `/ponytail-audit`, quando estiverem disponíveis e forem pertinentes.
9.3. Como conciliar Ponytail com a ambição do produto
A utilização de Ponytail não autoriza reduzir o escopo funcional aprovado pelo usuário.
Há uma diferença entre:
Ambição do produto: manter a visão completa do controlador ATC, copiloto, integração com SimConnect, dados do simulador, tráfego e demais funcionalidades especificadas no master prompt.
Simplicidade da implementação: implementar cada etapa com o menor código, número de dependências e complexidade necessários para satisfazer seus requisitos e critérios de aceitação.
Não elimine requisitos do produto para produzir menos código. Em vez disso, evite implementar antecipadamente funcionalidades de fases futuras, criar abstrações sem consumidores reais ou adicionar complexidade que não seja necessária para a etapa atual.
Ponytail também não deve ser usada como justificativa para remover:
Validação de dados em limites de confiança.
Segurança e proteção de credenciais.
Tratamento de erros que evite perda ou corrupção de dados.
Testes de lógica não trivial.
Compatibilidade com o MSFS 2020 e o SDK efetivamente utilizado.
Requisitos de confiabilidade e critérios de aceitação definidos no master prompt.
Qualquer funcionalidade expressamente solicitada pelo usuário.
Se houver conflito aparente entre uma solução minimalista e um requisito funcional explícito, preserve o requisito e simplifique a implementação, não o produto.
9.4. Persistência da orientação
Registre em `CLAUDE.md` que Ponytail é a skill de código preferida do projeto, no nível `full`, e que deve ser ativada/verificada em cada novo ambiente Claude Code compatível.
Inclua no `docs/HANDOFF.md` uma nota sobre:
Qual versão/revisão de Ponytail foi utilizada, se identificável.
Como foi instalada ou carregada.
Se estava efetivamente ativa na sessão.
Qualquer limitação do ambiente Cloud/Desktop.
Não copie uma versão resumida e incompleta da skill fingindo que isso equivale à instalação oficial. Caso utilize um adaptador de fallback, preserve a atribuição e a licença conforme os termos do repositório original.
---
10. FLUXO GIT E REVISÃO
Use Git desde o primeiro arquivo.
Branch principal: `main`.
Branch de preparação sugerida: `setup/repository-bootstrap`.
Branches posteriores devem ter nomes que identifiquem a fase ou tarefa.
Faça commits pequenos, descritivos e relacionados a uma unidade lógica de trabalho.
Não faça alterações destrutivas ou force push na branch principal.
Não sobrescreva trabalho existente sem antes inspecionar o histórico e o estado do repositório.
Prefira Pull Requests para integrar etapas concluídas.
Registre no `STATUS.md` o hash do commit e o link/número do Pull Request, quando houver.
Antes de concluir uma sessão, verifique `git status`, os commits publicados e se o remoto está atualizado.
O proprietário deverá revisar o Pull Request antes de integrar mudanças relevantes à `main`. Não faça merge automaticamente sem autorização explícita do proprietário, salvo se ele tiver instruído expressamente o contrário.
11. PROTOCOLO DE CONTINUIDADE PARA A PRÓXIMA CONTA CLAUDE
Quando outra conta Claude assumir o projeto, ela deverá:
Conectar-se ao mesmo repositório público `jeanluyac-sketch/ATC-AI-MSFS2020` usando uma conta GitHub com permissão de escrita; não é necessário nem desejado usar a conta proprietária se o usuário não quiser.
Selecionar a branch principal atualizada ou a branch de trabalho indicada no `HANDOFF.md`.
Sincronizar/clonar o estado mais recente do repositório.
Ler `CLAUDE.md`, `README.md`, `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/00_MASTER_PROJECT.md` e os documentos específicos da tarefa.
Conferir o estado Git e os commits recentes; não assumir que os arquivos vistos numa sessão anterior ainda são os mais recentes.
Identificar a próxima tarefa pendente no roadmap.
Continuar sem repetir trabalho concluído.
Atualizar `STATUS.md`, `HANDOFF.md`, decisões, rastreabilidade e testes ao concluir cada etapa.
Se a conta nova não tiver acesso a alguma conversa anterior, isso não deve bloquear o trabalho. A documentação versionada deve ser suficiente.
12. TAREFAS DESTA ETAPA PRELIMINAR
Execute apenas as tarefas abaixo antes de receber o master prompt completo:
Confirme que a conta GitHub autenticada é a conta da executora e que ela possui permissão Write no repositório público `jeanluyac-sketch/ATC-AI-MSFS2020`, pertencente a `jeanluyac-sketch`. Verifique também o proprietário/nome no `origin`.
Se o convite ainda não tiver sido aceito ou a permissão Write não estiver presente, pare e instrua o proprietário a adicionar a executora em Settings → Collaborators. Não peça que o proprietário faça login no computador dela.
Verifique se a sessão tem capacidade real de escrita no repositório. Não confunda leitura/sincronização com capacidade de criar branch e publicar alterações.
Verifique/instale a skill Ponytail a partir de `DietrichGebert/ponytail`; ative `/ponytail full` se o host suportar. Se não suportar, utilize apenas o adaptador oficial verificável e registre a limitação.
Crie a estrutura inicial de diretórios.
Crie `README.md`, `CLAUDE.md`, `.gitignore`, `.gitattributes`, `CHANGELOG.md`, `LICENSE-STATUS.md`, `docs/STATUS.md`, `docs/HANDOFF.md`, `docs/ARCHITECTURAL_DECISIONS.md`, `docs/RISKS_AND_OPEN_QUESTIONS.md` e `docs/PROJECT_IDENTITY.md`.
Crie placeholders para documentos futuros, sem inventar o conteúdo técnico que depende do master prompt.
Crie uma lista inicial de tarefas/issues para as fases do projeto, se a integração permitir.
Não implemente o aplicativo.
Não faça download de pacotes do MSFS, cartas ou dados externos.
Não adicione credenciais nem dados pessoais.
Faça commit e publique a branch de preparação.
Abra um Pull Request para revisão, se o ambiente permitir.
Atualize `STATUS.md` e `HANDOFF.md` com o estado final, a identidade do repositório, o estado da skill Ponytail e instruções exatas para a próxima etapa.
Se o master prompt for fornecido junto com este documento, armazene uma cópia integral em `prompts/MASTER_PROMPT_ATC_MSFS2020_REVISADO.md`, verifique se o arquivo está completo e, depois de concluir o bootstrap, inicie a análise do master prompt conforme suas instruções. Se o master prompt ainda não foi fornecido, pare após concluir o bootstrap e solicite-o.
13. CRITÉRIOS DE ACEITAÇÃO DESTA ETAPA
Esta etapa só estará concluída quando:
A conta GitHub autenticada tiver sido confirmada como a conta da executora, distinta da conta proprietária.
O repositório correto estiver identificado como `jeanluyac-sketch/ATC-AI-MSFS2020`, pertencente a `jeanluyac-sketch` e com visibilidade pública.
A executora tiver aceitado o convite e sua permissão Write tiver sido verificada.
A URL remota, o proprietário, a executora e suas permissões estiverem registrados em `docs/PROJECT_IDENTITY.md`, sem segredos.
A capacidade de escrita tiver sido efetivamente verificada.
A skill Ponytail oficial tiver sido verificada/instalada e o modo `full` ativado, ou a limitação/adaptador oficial tiver sido documentado com transparência.
A estrutura inicial estiver criada.
As regras de proteção de segredos e dados do simulador estiverem configuradas.
As instruções permanentes para agentes, incluindo Ponytail, estiverem registradas.
`STATUS.md` e `HANDOFF.md` descreverem o estado real, incluindo o método de carregamento da skill.
Os arquivos estiverem commitados e publicados em uma branch remota no repositório público compartilhado do usuário, sem dados privados ou segredos.
O proprietário souber qual branch, commit e Pull Request deve revisar.
Não houver segredos, credenciais ou dados licenciados indevidamente no commit.
Se algum critério não puder ser cumprido, informe explicitamente qual, por quê e qual ação manual é necessária. Nunca declare que fez push, commit, conexão ou autorização sem confirmação verificável.
---
14. INSTRUÇÃO FINAL
Trabalhe exclusivamente no repositório público compartilhado `https://github.com/jeanluyac-sketch/ATC-AI-MSFS2020`, pertencente à conta `jeanluyac-sketch`. A executora fará login na própria conta GitHub no computador dela, e o proprietário não fará login nesse computador. Antes de publicar, confirme que a conta autenticada é a da executora e que ela aceitou o convite e possui permissão Write no repositório do proprietário. Se essa permissão não existir, pare e solicite que o proprietário adicione a executora em Settings → Collaborators. Não crie outro repositório e não altere a visibilidade.
Verifique e utilize a skill oficial Ponytail, preferencialmente no modo `full`, conforme a seção 9. Ela deve manter a implementação pragmática e sem exageros, sem reduzir os requisitos funcionais do produto.
O GitHub deve preservar o código, os documentos, as decisões, o histórico de alterações e o estado do trabalho. Nenhuma etapa essencial pode existir somente na memória de uma conversa.
Depois que esta preparação estiver concluída, utilize o arquivo `MASTER_PROMPT_ATC_MSFS2020_REVISADO.md` como especificação principal do produto.
Mantenha o projeto modular, rastreável e preparado para continuar em outra conta Claude sem perda de contexto. Como o repositório é público, trate todo conteúdo versionado como público: não publique credenciais, dados pessoais, logs privados, dados extraídos do simulador nem materiais protegidos por licença. Este documento já incorpora as instruções de propriedade do repositório e Ponytail; não é necessário um adendo separado para esses dois assuntos.
