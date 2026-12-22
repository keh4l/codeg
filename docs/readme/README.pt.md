<h1 align="center">
  <img src="../../public/icon.svg" alt="Codeg logo" width="56" align="absmiddle" /> Codeg, versão personalizada
</h1>

<p align="center">
  <a href="https://github.com/keh4l/codeg/releases/latest"><img src="https://img.shields.io/github/v/release/keh4l/codeg?style=flat&color=e91e63" alt="Última versão" /></a>
  <a href="https://github.com/spacering-net/codeg"><img src="https://img.shields.io/badge/upstream-spacering--net%2Fcodeg-24292f?style=flat" alt="Projeto original" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/github/license/keh4l/codeg?style=flat" alt="Licença" /></a>
</p>

<p align="center">
  <sub><a href="../../README.md">简体中文</a> · <a href="./README.en.md">English</a> · <a href="./README.zh-TW.md">繁體中文</a> · <a href="./README.ja.md">日本語</a> · <a href="./README.ko.md">한국어</a> · <a href="./README.es.md">Español</a> · <a href="./README.de.md">Deutsch</a> · <a href="./README.fr.md">Français</a> · <strong>Português</strong> · <a href="./README.ar.md">العربية</a></sub>
</p>

<p align="center">
  <strong><a href="https://github.com/spacering-net/codeg">Codeg</a>, o espaço de trabalho multiagente de xintaofei, personalizado por keh4l</strong><br/>
  Todos os seus agentes de programação com IA num só lugar, trabalhando juntos. Este projeto é baseado no Codeg e mantido de forma independente.
</p>

<h3 align="center"><a href="https://github.com/keh4l/codeg/releases/latest"><ins>Baixar</ins></a> · <a href="#instalação"><ins>Instalação</ins></a> · <a href="https://docs.codeg.app"><ins>Documentação oficial</ins></a></h3>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../images/workspace-dark.png" />
    <img src="../images/workspace-light.png" alt="O espaço de trabalho do Codeg: uma conversa com um agente ao lado dos diffs ao vivo e dos arquivos do projeto" width="960" />
  </picture>
</p>

## Diferenças em relação à versão oficial

<table>
  <tr>
    <td width="50%" valign="top">🪟 <strong>Abas por janela</strong><br/>Com várias janelas no mesmo servidor, desative a sincronização de abas e cada janela mantém as suas; conversas e mensagens continuam sincronizadas.</td>
    <td width="50%" valign="top">🌐 <strong>Respostas e mensagens traduzidas</strong><br/>Cada parte da resposta do agente é traduzida para o seu idioma assim que termina, incluindo o raciocínio, os cartões de pergunta e as listas de tarefas, e uma mensagem vai para o inglês com uma tecla, com modelos de tradução da Alibaba Cloud ou da Tencent Cloud, em cerca de um segundo a cada 1.000 caracteres.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🧩 <strong>Sessões dos subagentes do Claude Code</strong><br/>As linhas de subagente ganham "Ver conversa", que abre a conversa completa dele como já acontece com o Codex; um subagente pode ser acompanhado enquanto trabalha.</td>
    <td width="50%" valign="top">📑 <strong>Abrir o menu da aba no tablet</strong><br/>Tablets de tela larga não têm clique direito: ao lado de Nova conversa aparece um botão “⋯” em cada barra de abas para colocar em mosaico, dividir, mover ou fechar em um toque; segurar qualquer aba e soltar sem arrastar também abre o menu, enquanto deslizar continua reordenando.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🎨 <strong>Os agentes geram imagens</strong><br/>Configure o endereço, a chave e os modelos da OpenAI, do Grok, do Gemini ou de um relay, e qualquer agente compatível com MCP cria e edita imagens e as salva onde indicar; a imagem aparece na conversa, e a chave nunca passa pelo agente.</td>
    <td width="50%" valign="top">⏳ <strong>Resultados para agentes com tempo limite curto</strong><br/>Alguns agentes esperam só de 30 a 60 segundos por uma chamada de ferramenta. Esta versão limita cada espera por agente, responde a tempo e busca o resto na chamada seguinte, então uma resposta demorada a uma pergunta não conta mais como sem resposta.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🗂️ <strong>Só os agentes que você usa</strong><br/>As configurações listam só os agentes que você adicionou; o resto fica em “Adicionar agentes”, com busca e vários de uma vez. Uma instalação nova ativa só os que estão instalados aqui, e o seletor de nova conversa fica curto.</td>
    <td width="50%" valign="top">📋 <strong>Toque longo para selecionar texto no celular</strong><br/>Um toque longo no texto de uma resposta ou da caixa de mensagem mostra as alças de seleção e o menu de copiar do próprio celular, em vez do menu da conversa; ao selecionar uma resposta com o dedo, Copiar texto / Citar / Perguntar aparecem abaixo da caixa de mensagem, longe do menu do celular.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🔁 <strong>Reiniciar o servidor pela web</strong><br/>Configurações → Sistema ganha “Reiniciar o codeg”: o codeg implantado num servidor reinicia sem entrar no servidor, e a página se reconecta sozinha; restaurar um backup num servidor agora também reinicia para aplicá-lo.</td>
    <td width="50%" valign="top">⏯️ <strong>Subagentes continuam de onde um erro os parou</strong><br/>Quando um subagente delegado para porque a rede caiu, a cota acabou, o login expirou ou o provedor devolveu um erro, o agente principal pode fazê-lo continuar na sessão original, com o contexto e o trabalho pela metade intactos, em vez de começar do zero numa nova.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🧭 <strong>Configurações agrupadas</strong><br/>A navegação das Configurações fica sob cinco títulos; páginas cheias reúnem as opções relacionadas num só cartão, toda página tem título e, no celular, um menu suspenso não espreme mais a descrição.</td>
    <td width="50%" valign="top">↩️ <strong>Subagentes acordam o agente principal ao terminar</strong><br/>Quando um subagente delegado termina, o resultado volta sozinho para o agente principal: se ele está livre, começa um turno novo e segue; se está ocupado, recebe no turno atual; e se você está mandando uma mensagem bem na hora, o resultado vai junto. O agente principal pode encerrar o turno assim que distribui o trabalho, sem ficar esperando para conferir os resultados.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">🌿 <strong>Subagentes trabalham no próprio worktree</strong><br/>O agente principal pode fazer um subagente mudar código num worktree e numa branch do git separados, para que vários em paralelo não atrapalhem uns aos outros; cada delegação pode definir o próprio modelo e nível de raciocínio, e um subagente que já terminou pode receber mais trabalho na mesma sessão.</td>
    <td width="50%" valign="top">🗣️ <strong>Intervir a qualquer momento</strong><br/>Enquanto o agente responde, a tecla de enviar coloca a sua mensagem no turno em andamento, e o agente a lê depois da etapa atual; com ⌘/Ctrl ela vai para a fila, para depois do turno. Dá para intervir com qualquer agente. A fila fica no servidor, então sobrevive a um recarregamento e acompanha você em outro dispositivo; parar ou um erro pausam a fila até você mandar continuar.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">✨ <strong>Visualização compacta estilo T3</strong><br/>Recolhe o trabalho de cada resposta em uma linha “Trabalhou por Xs” e exibe apenas o passo atual durante a execução; troca os cartões por uma árvore de arquivos alterados e mostra o rodapé ao passar o mouse. Inclui quatro níveis de ferramentas, minimapa lateral, busca ⌘/Ctrl+F em toda a conversa, citações clicáveis de volta à origem, quebra de linha e “Executar no terminal” em código, e tema preto puro “Carbono”.</td>
    <td width="50%" valign="top">🛰️ <strong>Acesso remoto mais ágil</strong><br/>Usando a versão web por um IP público: cerca de um segundo do recarregamento até poder digitar, o último turno de uma conversa longa visível em menos de um segundo, e voltar a uma conversa que você acabou de ver não fica mais em “Conectando”. Uma oscilação da rede é compensada sozinha: sem aviso de reconexão, sem perder texto.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">⚡ <strong>Botões reagem na hora, respostas saem em ritmo constante</strong><br/>Aprovar permissões, renomear, excluir, parar e intervir valem no instante do clique. Uma solicitação que não chegou é repetida e nunca é executada duas vezes; só uma falha real desfaz a mudança, com um aviso. Numa conexão lenta, a resposta não pula mais aos trancos: aparece em ritmo constante.</td>
    <td width="50%" valign="top">🏃 <strong>Aparece em andamento quando o Claude Code continua sozinho</strong><br/>Quando um comando em segundo plano, Monitor ou subagente em segundo plano termina, o Claude Code continua sozinho. Esta versão mostra esse turno em andamento com botão de parar e só avisa ao terminar; turnos autônomos do Codex e do Grok também atualizam a barra lateral e a aba para Em andamento.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🔐 <strong>Atualizações no Mac sem avisos repetidos do chaveiro</strong><br/>O Codeg criptografa nesse Mac os tokens, as chaves e os logins que gerencia. Após a primeira importação, as atualizações já não recorrem ao chaveiro para lê-los.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🔀 <strong>Ramificar para outro agente</strong><br/>Clique com o botão direito para ramificar uma conversa para Claude Code, Codex, Google Antigravity, Kiro CLI, Cursor ou Grok. A nova conversa abre no mesmo diretório de trabalho com as mensagens anteriores.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🛠️ <strong>Manutenção independente</strong><br/>O desenvolvimento e os lançamentos são feitos de forma independente na branch <code>main</code>. As mudanças do projeto original não são mais incorporadas regularmente. Algumas mudanças anteriores: O Kiro CLI integrado, a primeira coisa que esta versão adicionou, faz parte da versão oficial desde a 0.36.0. Os resumos do raciocínio do Claude Code usam, desde a 0.41.3-1, o interruptor da versão oficial: “Mostrar resumos do raciocínio do Claude” em Configurações → Agentes → Claude Code, desativado por padrão. A partir da 0.46.0-1, a próxima mensagem sugerida é preenchida como na versão oficial, agora com Espaço ou Tab. A partir da 0.49.0, criar e editar assistentes usa os assistentes pessoais da versão oficial (em linguagem natural, com cartão de confirmação e desfazer). O alternador de abas abertas no celular e a fixação automática de abas no modo móvel entraram na versão oficial na 0.50.2 (o botão com contador na barra de título alterna conversas e arquivos). Os turnos autônomos do Codex ao vivo entraram na versão oficial na 0.51.0; esta versão mantém os turnos autônomos do Claude Code e a sincronização do status Em andamento na barra lateral.</td>
  </tr>
</table>

<details>
<summary><strong>Abas por janela</strong>: detalhes</summary>
<br/>

- É a opção "Sincronizar abas de conversa entre janelas" em Configurações → Geral, ativada por padrão: todas as janelas e dispositivos do servidor (computador, tablet, celular) compartilham um único conjunto de abas abertas, como na versão oficial.
- Desativada, abrir, focar ou fechar uma aba de conversa em uma janela deixa as outras como estavam, e ao recarregar voltam as abas daquela janela.
- Conversas, mensagens e exclusões sempre chegam a todas as janelas, seja qual for a configuração.
- A opção fica salva no servidor: ao mudá-la em qualquer janela ou dispositivo, todas as janelas e dispositivos conectados a esse servidor mudam junto. (Até a 0.35.2-1 ela era salva por navegador e vinha desativada nos navegadores.)
- Solicitado ao projeto original em [spacering-net/codeg#547](https://github.com/spacering-net/codeg/issues/547).

</details>

<details>
<summary><strong>Respostas e mensagens traduzidas</strong>: detalhes</summary>
<br/>

- É ativado em Configurações → Tradução com uma chave de API da [Alibaba Cloud Bailian](https://bailian.console.aliyun.com/) ou da [Tencent Cloud TokenHub](https://console.cloud.tencent.com/tokenhub/apikey); cada plataforma cobra o próprio uso. O padrão é o `qwen-mt-flash` da Bailian, que levou cerca de 0,5 s por parágrafo nos testes.
- Respostas: com a chave "Tradução das respostas" ativada, cada parte de uma resposta é traduzida assim que o agente a termina (ao passar para uma ferramenta ou para o raciocínio, ou ao fim do turno), inteira em uma única solicitação para que o modelo a veja completa, e aparece no lugar do original; enquanto o agente escreve, você vê o original. O botão de tradução abaixo de cada resposta volta ao original ou, com a tradução automática desativada, traduz só aquela resposta. O raciocínio é traduzido quando você o expande (o título de uma linha que aparece mesmo recolhido fica no original) e segue o mesmo botão; blocos de código e chamadas de ferramentas não são traduzidos. O botão de copiar copia o que está na tela.
- Nomes de sessão: com a tradução automática de respostas ativada, os nomes que o agente dá às sessões também aparecem no seu idioma, na barra lateral, nas abas e no cabeçalho da conversa. Um nome que você mesmo deu fica como está, e passar o ponteiro sobre uma sessão na barra lateral mostra o original.
- Cartões de pergunta: quando um agente pergunta algo, a pergunta e as opções aparecem traduzidas por padrão (dá para desligar em Configurações → Tradução), e o botão no canto superior direito do cartão alterna entre original e tradução; a resposta continua indicando a opção do agente. Uma resposta digitada em "Outro" é traduzida para o idioma de destino pelo botão ao lado ou por `⌘⇧L`, e o mesmo botão a restaura; com "Traduzir ao enviar" ativado, ela é traduzida ao enviar. Perguntas marcadas como secretas nunca são enviadas para tradução.
- Listas de tarefas: os passos da lista de tarefas do agente (a linha "Atualizou o plano" numa resposta, o plano flutuante sobre a conversa e o plano em Detalhes da sessão) aparecem traduzidos por padrão, a lista inteira numa só requisição (dá para desligar em "Traduzir listas de tarefas automaticamente" em Configurações → Tradução). O botão abaixo da lista, ao expandir essa linha (no plano flutuante, na barra de título), alterna entre original e tradução; com a opção desligada, o mesmo botão traduz manualmente.
- Mensagens: o botão de tradução da caixa de mensagem, `⌘⇧L` (`Ctrl+Shift+L` no Windows e no Linux) ou o menu de contexto traduzem a caixa no lugar para o idioma de destino (inglês por padrão). Menções, comandos de barra, caminhos e código ficam como estão, e `⌘Z` traz o original de volta de uma vez. Só é traduzida quando você pede, então um rascunho pela metade nunca sai da máquina. "Traduzir ao enviar" faz isso a cada envio. Depois de enviada, o botão de tradução ao lado da mensagem volta ao que você escreveu antes de traduzir, e copiar segue o que é exibido.
- Ao atingir um limite de solicitações, passa para o `qwen-mt-lite` ou para o outro mecanismo; um glossário fixa como certos termos são traduzidos, e uma entrada sem tradução mantém o termo como está.
- As chaves de API ficam fora do banco principal. O botão do olho em Configurações mostra uma chave salva. As solicitações de tradução se conectam diretamente, sem proxy, e só usam o proxy quando a rede não permite outra saída.
- A tradução das respostas serve só para exibição: o histórico da conversa mantém o texto original do agente. O que você escreveu antes de traduzir uma mensagem fica guardado no banco de dados local, e limpar o cache de tradução não o apaga.

</details>

<details>
<summary><strong>Sessões dos subagentes do Claude Code</strong>: detalhes</summary>
<br/>

- O Claude Code guarda a conversa inteira de cada subagente (ferramenta Agent / Task) em um arquivo próprio, `~/.claude/projects/<projeto>/<id da sessão>/subagents/agent-<id>.jsonl`. Na versão oficial a linha do subagente mostra só um resumo do processo e o resultado final (a de um subagente em segundo plano, nem o resumo), e esse arquivo não pode ser aberto.
- Esta versão adiciona à linha do subagente o link "Ver conversa ↗", que abre esse registro em um painel lateral: a tarefa recebida, o raciocínio e as respostas, e cada chamada de ferramenta com entrada e saída. É o mesmo link das linhas de subagente do Codex e do Grok.
- O link aparece assim que o subagente começa, em primeiro ou em segundo plano. Aberto enquanto ele ainda trabalha, o painel se atualiza a cada 2 segundos e mostra como "Em execução" a chamada de ferramenta que está rodando. Aberto depois de recarregar a conversa, mostra o registro como estava naquele momento; feche e abra de novo para ver o mais recente.
- Conversas anteriores também funcionam, desde que o arquivo do subagente ainda exista.

</details>

<details>
<summary><strong>Abrir o menu da aba no tablet</strong>: detalhes</summary>
<br/>

- Tablets de tela larga (768 px ou mais) exibem a barra de abas de desktop, onde Exibição em mosaico, Dividir à direita / abaixo, Dividir e mover, Mover para grupo, Fechar outras e Fechar todas ficam apenas no menu de contexto. Em telas sensíveis ao toque, segurar uma aba sempre iniciava o arraste para reordenar e impedia o menu de abrir.
- Em dispositivos com ponteiro tátil (tablets), esta versão adiciona um botão “⋯” ao lado de Nova conversa em cada barra de abas (inclusive em cada painel dividido) que abre com um toque o menu completo da aba ativa. No desktop com mouse ele não aparece.
- Para agir direto em uma aba inativa, segure-a por 0,5 s e solte sem mover o dedo: o menu contextual dela abre ali mesmo. Arrastar mais de 10 px continua reordenando e movendo entre grupos como antes.

</details>

<details>
<summary><strong>Os agentes geram imagens</strong>: detalhes</summary>
<br/>

- Em Configurações → Geração de imagens, adicione um serviço: escolha API da OpenAI (a própria OpenAI, o Grok e a maioria dos relays) ou API do Gemini (o próprio Google ou um relay), deixe o endereço vazio para usar o oficial e adicione a chave e nomes de modelo como `gpt-image-2`, `grok-imagine-image-2.0` ou `gemini-3-pro-image`. Dá para adicionar vários. Testar gera uma imagem pequena de baixa qualidade para conferir se funciona; ela é cobrada pelo serviço.
- Com o interruptor do topo da página ligado (o mesmo de "Gerar imagens" em Configurações → Colaboração → Ferramentas na conversa, desligado por padrão) e pelo menos um serviço com chave e modelo, os agentes iniciados a partir daí ganham duas ferramentas, `image_generate` e `image_get_result`. O agente pode escolher o modelo, a proporção, a resolução e um fundo transparente, e passar imagens de referência para editar uma imagem existente; sem modelo, vale o padrão das configurações.
- O agente decide onde a imagem é salva; um caminho relativo parte da pasta de trabalho da conversa. Sem caminho, as imagens vão para `~/.codeg/generated-images/<data>/`, pasta que pode ser trocada nas configurações.
- Cada imagem ganha um cartão na conversa: enquanto é gerada, os segundos até agora; depois, a imagem, onde foi salva (clique para abrir), o serviço e o modelo, o tamanho e o tempo que levou. A imagem é lida do arquivo, então depois de recarregar a conversa ela continua visível enquanto o arquivo existir.
- Por padrão o agente também recebe uma cópia com cerca de 512 pixels de largura, para ver o resultado antes de decidir se muda algo; isso ocupa parte do contexto dele. Desative nas configurações se o modelo do agente não consegue ler imagens.
- Uma imagem costuma levar de dezenas de segundos a dois minutos. Quando isso passa do que o agente consegue esperar por uma chamada de ferramenta, ele recebe primeiro um id de tarefa e busca a imagem com `image_get_result`; veja a próxima seção.
- Quem faz a chamada é o próprio Codeg; o agente recebe só o arquivo de imagem. As chaves de API ficam fora do banco principal e não fazem parte da sincronização de configurações.

</details>

<details>
<summary><strong>Resultados para agentes com tempo limite curto</strong>: detalhes</summary>
<br/>

- Quanto um agente espera por uma chamada de ferramenta MCP varia: ZCode, 30 segundos; Cursor e Kimi, 60 segundos; Codex, 5 minutos; Claude Code, OpenCode, Qoder, CodeBuddy, Grok e, desde a 0.12, DeepSeek, praticamente sem limite. Na versão oficial, `get_delegation_status` (esperar o resultado de uma tarefa delegada) pode esperar muito numa só chamada e `ask_user_question` (uma pergunta para você) espera até você responder; passado o prazo, o agente trata a chamada como falha e segue em frente, então a pergunta conta como sem resposta.
- Esta versão dá a essas ferramentas um teto por agente, abaixo do prazo dele: por exemplo 20 segundos no ZCode, 45 segundos no Cursor, 4 minutos no Codex; agentes sem limite ficam sem teto, como na versão oficial. Ao chegar ao teto sem resultado, a chamada volta e diz ao agente como continuar esperando.
- Perguntas: se você ainda não respondeu, o cartão da pergunta continua onde está e o agente segue esperando com uma ferramenta nova, `get_question_answer`; quando você responde, a resposta aparece no cartão original.
- Em “N em execução”, cada subagente tem um botão “Parar”, e o cabeçalho mostra “Parar tudo” quando há dois ou mais. O resultado de um subagente parado ali não é devolvido ao agente principal.
- Tarefas delegadas: cada chamada a `get_delegation_status` espera no máximo até o teto e devolve o estado atual das tarefas. Com “Acordar o agente principal quando um subagente terminar” ativado, o agente principal em geral nem precisa esperar: os resultados chegam sozinhos; veja “Subagentes acordam o agente principal ao terminar”. A geração de imagens funciona do mesmo jeito; veja a seção anterior.
- Enquanto espera, o agente recebe um aviso de progresso a cada 10 segundos, o que permite aos agentes que estendem o prazo com o progresso, como o CommandCode, esperar mais.

</details>

<details>
<summary><strong>Só os agentes que você usa</strong>: detalhes</summary>
<br/>

- São 20 agentes integrados, e a versão oficial ativa todos, instalados ou não: uma lista longa nas configurações, um seletor de nova conversa cheio de agentes não instalados (a página de conversa nunca instala nenhum, então escolher um não leva a nada) e uma verificação de cada um sempre que a página de configurações abre.
- Nesta versão, Configurações → Agentes lista só “Meus agentes”, que ainda podem ser reordenados arrastando. “Adicionar” na barra de título e a linha abaixo da lista abrem “Adicionar agentes”: busque por nome ou descrição, filtre por instalados / não instalados, encontre primeiro os já instalados nesta máquina e adicione vários de uma vez. Um não instalado é instalado pelos detalhes depois de adicionado.
- O interruptor nos detalhes de um agente é “Meus agentes”: desligue para tirar o agente da lista, com desfazer. É a configuração “ativado” da versão oficial, então o seletor de nova conversa, a delegação e todo o resto seguem ele.
- Ao abrir a página de configurações, só “Meus agentes” são verificados; qualquer outro agente é verificado quando você o abre.
- Quando o codeg ainda não tem configurações para um agente (uma instalação nova, ou um agente integrado adicionado por uma versão posterior), ele o ativa só se o detectar como instalado aqui. Para o codeg, um agente está instalado quando o adaptador ACP ou a CLI que ele executa está pronto; uma instalação nova muitas vezes não tem nenhum e a lista começa vazia: escolha em “Adicionar agentes”. Um agente que você instalar depois não é adicionado sozinho, e as configurações existentes nunca mudam.
- Ao atualizar de uma versão anterior com agentes não instalados em “Meus agentes”, um aviso no topo da lista oferece uma vez “Manter só os instalados” ou deixar como está (a escolha é lembrada por dispositivo).
- Nas configurações do agente de uma nova conversa (na caixa de texto), a lista lateral de agentes termina com um “+” que abre “Adicionar agentes”. Sem nenhum agente ativado, o botão do aviso mostrado ali também abre “Adicionar agentes”.

</details>

<details>
<summary><strong>Toque longo para selecionar texto no celular</strong>: detalhes</summary>
<br/>

- Na versão oficial, toda a área da conversa e a caixa de mensagem têm menus próprios, e um toque longo com o dedo também os abre: ao segurar uma resposta por cerca de 0,7 s aparece o menu da conversa (Nova conversa, Exportar conversa…); no Android, o evento que o toque longo envia também é cancelado, e com ele a seleção de palavras do próprio celular. Em HTTPS, um toque longo na caixa de mensagem abre o menu próprio dela, Cortar / Copiar / Selecionar tudo. As alças de seleção e o menu de copiar do celular nunca aparecem, então copiar texto das respostas e da caixa de mensagem fica difícil.
- Esta versão deixa o toque longo com o dedo ou a caneta para o celular: selecionar, arrastar as alças, copiar e colar são os do próprio celular. O clique direito com o mouse continua abrindo os dois menus, também em um computador com tela sensível ao toque.
- Na versão oficial, a bolha Copiar texto / Citar / Perguntar de uma resposta selecionada fica ao lado da seleção, e o menu do celular também, acima ou abaixo conforme o celular decide; a página não consegue ler a posição dele nem movê-lo, então os dois muitas vezes se sobrepõem. Nesta versão, uma seleção feita com o dedo coloca esses botões e o número de caracteres selecionados abaixo da caixa de mensagem, no lugar da linha de pasta e branch até a seleção sumir; o menu do celular não passa da caixa de mensagem. Perguntar recebe a pergunta nessa mesma linha. Numa seleção feita com o mouse, a bolha continua aparecendo acima.
- As Mensagens rápidas do menu da caixa de mensagem também ficam no “+” no canto inferior esquerdo da caixa; traduzir uma mensagem tem um botão próprio.
- No iOS, o menu do sistema para o texto comum de uma página web não tem Selecionar tudo (só os campos de texto têm); para copiar uma resposta inteira, use o botão de copiar abaixo dela.

</details>

<details>
<summary><strong>Reiniciar o servidor pela web</strong>: detalhes</summary>
<br/>

- Implantada num servidor, a versão oficial não oferece como reiniciar o codeg pela página web: depois de mudar uma configuração que precisa de reinício (aparência, idioma, lista de provedores, proxy do navegador…), ou quando o serviço apresenta problemas, é preciso entrar no servidor e reiniciá-lo lá. Restaurar um backup num servidor é igual: a restauração só vale depois de reiniciar, mas o reinício que ela chama só aceita uma atualização preparada, então sempre termina com “não foi possível reiniciar o serviço, reinicie manualmente”.
- Esta versão adiciona “Reiniciar o codeg” sob “Atualização de software” em Configurações → Sistema. “Reiniciar” pede confirmação, e a caixa de diálogo diz quantas conversas estão em andamento e serão interrompidas; depois faz uma contagem regressiva, espera o serviço voltar e recarrega a página. As outras janelas abertas também mostram “Reiniciando” na barra de status.
- Reinicia do mesmo jeito que uma atualização no local: com Docker ou o supervisor (`--supervise`), o supervisor o inicia de novo após `CODEG_RESTART_DELAY_MS`; rodando sozinho, o processo reinicia no mesmo lugar (systemd e afins continuam vendo o mesmo processo). Um reinício comum não entra no período de teste da atualização nem dispara a reversão automática dela. Não é possível reiniciar enquanto uma atualização está sendo baixada ou instalada.
- Depois de restaurar um backup num servidor, “Reiniciar agora” no painel de resultado usa o mesmo reinício, então a restauração passa a valer sozinha.
- Só nas versões de servidor: não aparece no app de desktop nem num navegador conectado ao serviço web integrado de um desktop; reiniciar pela web ainda não está disponível em servidores Windows.

</details>

<details>
<summary><strong>Subagentes continuam de onde um erro os parou</strong>: detalhes</summary>
<br/>

- Quando você menciona um agente com @ numa mensagem, o agente principal passa o trabalho para ele com `delegate_to_agent`, e ele o faz na própria subsessão. Na versão oficial, `resume_delegation` só recupera subtarefas canceladas ou cortadas por uma falha do aplicativo; se o turno do subagente termina com erro (rede caída, cota ou limite de taxa atingido, login expirado, pedido recusado pelo provedor, orçamento de tokens esgotado…), ele fica como “falhou”, e o agente principal só pode abrir outra subsessão e recomeçar do zero, perdendo o contexto do trabalho pela metade.
- Esta versão também trata essas falhas como interrupções: o resultado da subtarefa diz que a sessão e o trabalho parcial foram mantidos e que `resume_delegation` a continua depois que a causa for resolvida. O agente principal então segue na subsessão original, com o mesmo task_id, e o cartão original do subagente na conversa volta a mostrar o progresso.
- Como usar: quando a rede voltar, a cota for recarregada ou você fizer login de novo, peça ao agente principal para deixar o subagente continuar.
- Uma tarefa que falhou antes de ter sessão (o agente não conseguiu iniciar, por exemplo) não tem o que continuar e precisa ser delegada de novo. Para acrescentar trabalho a uma subtarefa que já terminou, use `continue_delegation`; veja “Subagentes trabalham no próprio worktree”.

</details>

<details>
<summary><strong>Configurações agrupadas</strong>: detalhes</summary>
<br/>

- A navegação é agrupada sob cinco títulos (Básico, Agentes, Conteúdo, Controle, Conexões e manutenção); as páginas e a ordem são as da versão oficial.
- Aparência, Geral, Sistema, Controle de versão e Tradução reúnem as configurações relacionadas num cartão com o nome do grupo acima, e uma configuração com um só interruptor ou menu vira uma linha: nome e descrição à esquerda, controle à direita. Aparência passa de doze cartões para três grupos; em Controle de versão, «Adicionar conta» vai para o cabeçalho de cada seção.
- Toda página começa com título e uma descrição de uma linha; o interruptor do proxy é igual aos outros; no celular, um menu ou botão que não cabe vai para baixo da descrição; numa janela larga do navegador, as páginas de formulário têm largura limitada e centralizada.

</details>

<details>
<summary><strong>Subagentes acordam o agente principal ao terminar</strong>: detalhes</summary>
<br/>

- Na versão oficial, depois de mandar um subagente, o agente principal só fica sabendo do resultado se consultar por conta própria com `get_delegation_status`: ou fica bloqueado esperando, ou consulta de tempos em tempos. Assim que encerra o turno, ninguém avisa quando o subagente termina; é preciso esperar você mandar outra mensagem lembrando de consultar.
- Esta versão devolve o resultado ao agente principal quando um subagente termina (ou para no meio por um erro):
  - Agente principal livre: depois de 2 segundos (os que terminam juntos viram uma coisa só), começa sozinho um turno novo, e o agente principal segue a partir dos resultados;
  - Agente principal no meio de um turno: Claude Code, Codex, DeepSeek, Devin, Grok e Kiro recebem direto nesse turno; os outros agentes (incluindo o Antigravity, sem confirmação imediata) recebem num turno novo que começa sozinho quando esse acaba;
  - Você está mandando uma mensagem bem na hora: os resultados vão junto com ela.
- A conversa mostra uma linha “Resultados das subtarefas devolvidos” com cada subagente, se terminou ou falhou e quanto tempo levou; expandida, mostra um resumo de cada resultado e “Abrir sessão”. Os que foram junto com a sua mensagem aparecem embaixo dela como “N resultados de subtarefas anexados”. Essa linha é o codeg falando com o agente principal: não é repassada aos canais de chat como se fosse você falando, nem usada para dar título à sessão.
- Resultados que o agente principal já pegou por conta própria com `get_delegation_status` ou `cancel_delegation` não são enviados de novo; subtarefas canceladas pelo agente principal ou por você não são enviadas.
- Ao clicar em Parar, só o turno do agente principal para; os subagentes dele que estão rodando continuam trabalhando, como na versão oficial (desde a 0.50.0, interromper o agente principal não para mais os subagentes). Para parar subagentes, use “Parar” ou “Parar tudo” em “N em execução”. Depois que você para o agente principal, depois que o turno dele termina com erro (limite de taxa, rede caída etc.) e depois de 20 continuações automáticas seguidas, nenhum turno novo começa sozinho: os resultados dos subagentes (inclusive os que já tinham terminado sem ser entregues) esperam a sua próxima mensagem, e um aviso ao lado de “N em execução” diz isso.
- O interruptor é “Acordar o agente principal quando um subagente terminar” em Configurações → Colaboração → Colaboração multiagente → Geral, ativado por padrão, e vale para as sessões iniciadas depois; desligado, fica como na versão oficial: o agente principal precisa consultar por conta própria.

</details>

<details>
<summary><strong>Subagentes trabalham no próprio worktree</strong>: detalhes</summary>
<br/>

- Na versão oficial, todos os subagentes trabalham na pasta de trabalho do agente principal, então dois subagentes mandados ao mesmo tempo para mudar código mexem nos mesmos arquivos; o modelo é definido de antemão no assistente @ ou nas Configurações, e o agente principal não consegue escolher conforme a tarefa; e, se depois de terminar for preciso mudar mais alguma coisa, só abrindo uma sessão nova e explicando tudo de novo.
- Esta versão acrescenta três parâmetros a `delegate_to_agent`:
  - `isolation: "worktree"`: o subagente trabalha num worktree do git novo, na branch `delegate/<id>`, criado a partir do commit em que o agente principal está; as mudanças ainda sem commit do agente principal não estão nele, e a resposta à delegação avisa disso. O worktree fica no “Local do worktree” de “Tarefas a fazer” (ao lado do repositório, se não houver um definido), numa pasta chamada `<repo>-delegate-<id>`. Quando o subagente termina, o resultado informa o caminho, a branch e o que mudou; o agente principal revisa e faz o merge com git, ou deixa para você. Só funciona num repositório git com pelo menos um commit.
  - `model` e `config`: um modelo e opções só para esta delegação (como `{"reasoning_effort": "high"}`), aplicados por cima dos padrões do assistente @ ou das Configurações; as opções não informadas continuam como estavam. Quando o subagente inicia, eles são conferidos com as opções que ele realmente oferece: se alguma não bater, ele não é liberado para começar, e o agente principal fica sabendo o que está disponível; opções que ele nem tem são ignoradas, e a resposta avisa.
- Ferramenta nova, `continue_delegation`: passa mais trabalho para uma subtarefa que já terminou (concluída, com falha ou cancelada), na subsessão original, mantendo o contexto, a pasta de trabalho, o modelo e as opções; o resultado também volta para o agente principal. Cada acréscimo é uma rodada nova, com um task_id novo. Divisão com `resume_delegation`: resume continua o que foi interrompido no meio; continue pede mais depois que está pronto.
- A linha da delegação mostra depois do título etiquetas com o modelo, a branch e “Rodada N”; expandida, mostra o modelo, as opções e o estado do worktree (de que commit saiu, quantos arquivos mudaram). “Abrir” abre o worktree no espaço de trabalho (lá você vê as mudanças, faz commit e merge), e “Remover worktree” o remove, junto com a branch se quiser.
- Os worktrees não são removidos sozinhos. Ao excluir uma subsessão que usou um, a confirmação ganha a opção “Também remover o worktree”; se houver mudanças sem commit dentro, ela vem desmarcada por padrão e diz quantas são.

</details>

<details>
<summary><strong>Intervir a qualquer momento</strong>: detalhes</summary>
<br/>

- Na versão oficial, Enter põe a mensagem na fila enquanto o agente responde; intervir fica escondido atrás da setinha ao lado de Enviar e só entra direto no turno nos agentes com intervenção nativa (Claude Code, Codex, DeepSeek 0.14.0+, Devin, Antigravity 1.5.0+). Os outros usam “Feedback ao vivo (Direcionamento)” (ligado por padrão) e recebem só uma nota que talvez leiam quando consultarem. A fila vive no navegador atual e some ao recarregar, e depois de parar a próxima mensagem da fila sai na hora.
- Esta versão segue o T3 Code:
  - O botão de enviar: Parar com a caixa vazia; com conteúdo, o ícone diz o que um clique faz — intervir (↱) ou pôr na fila (lista +). Segurando ⌘/Ctrl o ícone troca, e ⌘/Ctrl+clique faz o outro; no celular, um toque longo em Enviar escolhe o outro para essa mensagem.
  - Intervir é o padrão; “Enviar enquanto o agente responde” em Configurações → Geral → Abas e entrada muda para a fila, só neste dispositivo.
  - Teclas (alteráveis em Configurações → Atalhos): Enter envia do jeito padrão; ⌘/Ctrl+Enter do outro; ⌘/Ctrl+Shift+Enter coloca no turno a mensagem mais antiga da fila; Alt+↑ com o cursor no início da caixa edita a última da fila.
  - Comandos de barra sempre vão para a fila, assim como uma intervenção enquanto o agente compacta o contexto.
- Como uma intervenção chega: Claude Code, Codex, DeepSeek 0.14.0+, Devin, Grok, Kiro (só texto) e Antigravity 1.5.0+ a recebem no turno em andamento e a leem depois da etapa atual. Qualquer outro agente tem o turno parado e recomeçado na mesma sessão com a sua mensagem: a resposta interrompida se recolhe em “Tentativa interrompida por uma intervenção”, a etapa em andamento se perde e os subagentes delegados continuam. Grok sem intervenção nativa só usa a fila (o cancelamento dele também para a ferramenta em execução).
- Uma mensagem de intervenção é marcada “Intervenção”, e “Intervenção · aguardando leitura” enquanto está a caminho; as marcas sobrevivem a um recarregamento.
- A fila fica no servidor: todas as janelas e dispositivos veem a mesma, e ela sobrevive a recarregamentos e reinícios. No computador aparece em balões tracejados no fim da conversa, no celular acima da caixa de texto; cada mensagem pode ser enviada agora (no turno em andamento, ou como turno novo se estiver ocioso), editada, removida e reordenada arrastando. O servidor envia a próxima quando um turno termina normalmente, mesmo com todos os navegadores fechados, levando os resultados de subtarefas ainda não entregues.
- Parar, um turno que termina em erro (limite de uso, rede…) ou reiniciar o servidor pausa a fila: acima da caixa aparece “Fila pausada” com “Continuar”; Continuar, Enter com a caixa vazia ou uma mensagem nova liberam a fila. Uma intervenção ainda a caminho quando você para é avisada como não entregue, com um botão para devolvê-la à caixa.
- O “Feedback ao vivo” (notas) da versão oficial saiu: não há chave nas configurações, e os agentes não recebem mais a ferramenta `check_user_feedback`; a ferramenta oficial `steer_delegation` só envia a subagentes em execução com intervenção nativa.

</details>

<details>
<summary>Detalhes sobre <strong>Visualização compacta estilo T3</strong></summary>
<br/>

- <strong>Ativa por padrão, reversível a qualquer momento</strong>: alterne instantaneamente entre “Compacto (estilo T3)” e “Linha do tempo (clássico)” em Configurações → Aparência → Estilo da conversa (salvo por dispositivo).
- <strong>Linha ao vivo e recolhimento automático</strong>: enquanto o agente trabalha, “Trabalhando há Xs” é uma linha de tempo com um brilho que a percorre; cada grupo de ferramentas concluído vira uma linha de resumo (“Leu 2 arquivos, buscou uma vez”), o texto intermediário fica no lugar e o passo em andamento tem sua própria linha com brilho — clicar nela abre esse grupo. Ao terminar, a mesma linha vira ali mesmo “Trabalhou por Xs ›” e tudo antes da resposta se recolhe; ao abrir, voltam essas linhas de resumo, e cada grupo mostra seus passos numa caixa curta com rolagem própria e bordas esmaecidas. Abrir ou fechar mantém a linha clicada no lugar. Falhas não recuperadas, aprovações pendentes, perguntas, planos, subagentes ativos e imagens geradas ficam sempre fora do recolhimento; um turno aberto durante a execução continua aberto.
- <strong>Quatro níveis de ferramentas</strong>: Mostrar tudo, Ocultar bem-sucedidas, Ocultar tudo e Modo zen nas Configurações ou no menu “…” do cabeçalho.
- <strong>Árvore de arquivos e diff</strong>: diretórios únicos mesclados, expandido até 8 arquivos, virtualizado acima de 250 linhas; clique abre o painel de diff, novos HTML/Markdown/imagens têm pré-visualização inline e linhas de edição também abrem o diff diretamente.
- <strong>Cartões de arquivo do Antigravity</strong>: Expanda as leituras para ver o conteúdo e os números de linha nas visualizações compacta e de linha do tempo. Arquivos novos mostram seu conteúdo; sobrescritas, acréscimos ao fim e edições mostram as diferenças reais entre antes e depois. As diferenças salvas continuam visíveis ao reabrir a conversa. Registros antigos sem o conteúdo original não exibem uma comparação.
- <strong>Balões agrupados e rodapé no hover</strong>: mensagens seguidas agrupadas, colagem de imagens dentro do balão, recolhimento só acima de 22rem e ações no hover (hora, copiar e edição inline com reenvio da versão oficial nos agentes compatíveis). O rodapé da resposta aparece no hover (sempre visível na última); tok/s desativado por padrão. Enviar fixa sua mensagem a 24px do topo.
- <strong>Minimapa, busca completa, citações e tema Carbono</strong>: minimapa no desktop, ⌘/Ctrl+F pesquisa todo o histórico (carregando turnos antigos e abrindo seções recolhidas), citações clicáveis que saltam e destacam por 2s, quebra de linha e colagem sem executar em novo terminal para blocos shell, e tema preto puro “Carbono”.

</details>

<details>
<summary><strong>Acesso remoto mais ágil</strong>: detalhes</summary>
<br/>

- Num link público com latência alta e perda de pacotes, a versão oficial fica lenta: o texto em streaming sai em um quadro de WebSocket por pedacinho, e cada quadro espera a confirmação do anterior (Nagle), então o texto chega em blocos a cada meio segundo. Um único pacote perdido faz o controle de congestionamento padrão cortar a velocidade de envio pela metade, e os 1,9 MB de scripts da primeira abertura levam mais de vinte segundos. Uma reconexão baixa de novo o snapshot inteiro da conversa. As capturas de tela vão embutidas na conversa em base64 e são enviadas inteiras a cada abertura. Ao abrir uma conversa, o servidor analisa o mesmo registro três vezes. Sair de uma conversa desconecta o agente dela, então voltar exige reconectar e recarregar tudo.
- O que esta versão consegue (link simulado: 368 ms de ida e volta, 7% de perda de pacotes, agente simulado; uma conversa de 150 turnos com 10 capturas de tela):

  |  | Versão oficial | Esta versão |
  | --- | --- | --- |
  | Da primeira abertura até poder digitar | 24,8 s | 8–14 s |
  | Do recarregamento até poder digitar | 2,7 s | 1,1–1,2 s |
  | De abrir uma conversa longa até ver o último turno | 12,3 s | 0,8 s |
  | Voltar a uma conversa que você acabou de ver | 6,3 s (recarrega tudo) | 0,2 s |
  | Intervalo entre atualizações do texto durante a resposta (mediana / percentil 95) | 366 / 460–731 ms | 34–38 / 66–100 ms |

- Conexão: o servidor desliga o Nagle e usa o controle de congestionamento BBR (perda de pacotes não é mais tomada como congestionamento), e mantém pequena a fila de dados não enviados no kernel, para que um sinal de vida nunca espere atrás de um bloco grande. O WebSocket ganha o subprotocolo `codeg-events.v2`: o texto em streaming é juntado em um quadro a cada 100 ms, e quadros grandes são comprimidos e divididos. A página verifica a cada 5 segundos e só considera a conexão perdida depois de 15 segundos sem sinal; aí reconecta na hora e recebe só os eventos que perdeu. Se a conexão voltar em até 8 segundos, nenhum aviso aparece, e uma queda de 3 ou 8 segundos nem precisa de reconexão. O app desktop conectado a um servidor remoto também usa a v2.
- Abrir uma conversa: as capturas de tela carregam à parte, sob demanda, primeiro como miniatura, e não são baixadas de novo depois de vistas. Saída de ferramenta acima de 24 KB vem primeiro só com o começo e o fim, e o texto completo é buscado quando você expande. A primeira tela busca só os turnos mais recentes, pelo tamanho. O servidor guarda em cache as conversas do Claude Code já analisadas e só analisa de novo se o registro mudar.
- Trocar de conversa: sair de uma conversa deixa o agente dela estacionado em vez de desconectá-lo, e ao voltar ele é retomado direto. Pressionar ou passar o ponteiro sobre uma conversa na barra lateral já começa a buscá-la. Agentes estacionados ocupam memória, então o servidor mantém no máximo 6 ociosos e, além disso, desconecta os que estão há mais tempo sem uso.
- Inicialização: arquivos estáticos com hash ficam em cache permanente; recarregar vai direto para o espaço de trabalho; as 20 solicitações de que a inicialização precisa viram uma só, enviada antes de os scripts da página terminarem de baixar.
- Variáveis de ambiente do servidor (raramente necessárias):

  | Variável | Padrão | O que faz |
  | --- | --- | --- |
  | `CODEG_WS_COALESCE_MS` | `100` | Janela para juntar o texto em streaming em um quadro (ms, no máximo 1000; `0` não junta) |
  | `CODEG_TCP_CONGESTION` | `bbr` | Controle de congestionamento das conexões web; se o kernel não tiver, usa o padrão do sistema; vazio ou `off` não altera |
  | `CODEG_TCP_NOTSENT_LOWAT` | `65536` | Máximo de bytes não enviados que o kernel segura por conexão; `0` sem limite |
  | `CODEG_ACP_MAX_IDLE_CONNECTIONS` | `6` | Quantos agentes estacionados ociosos manter; `0` sem limite (os ociosos continuam sendo liberados por tempo) |
  | `CODEG_ACP_IDLE_HOLD_GRACE_SECS` | `90` | Segundos sem uso até um agente estacionado contar como ocioso |
  | `CODEG_DETAIL_CACHE_ENTRIES` | `6` | Quantas conversas do Claude Code analisadas guardar em cache; `0` desativa o cache |

</details>

<details>
<summary><strong>Botões reagem na hora, respostas saem em ritmo constante</strong>: detalhes</summary>
<br/>

- Na versão oficial, todo botão espera a resposta do servidor: com 368 ms de ida e volta, o cartão de uma permissão aprovada leva 0,4 s para sumir, renomear e excluir levam meio segundo, e Parar não dá sinal de que foi clicado. Uma solicitação perdida no caminho simplesmente falha. Quando a rede oscila, as respostas pulam aos trancos.
- Esta versão:
  - Renomear, excluir, fixar, mudar o status, a cor, o alias e o agente padrão de uma pasta, remover uma pasta do espaço de trabalho, aprovar permissões, responder perguntas e aprovar planos: a mudança é feita localmente e aparece no instante do clique. Se o servidor recusar e a tela ainda mostrar a sua mudança, ela é desfeita com um aviso; um modelo ou uma opção que não foi aplicado também volta ao valor anterior.
  - Em caso de erro de rede, essas solicitações são repetidas até duas vezes. As que criam algo — enviar uma mensagem, uma conversa nova, intervir, pôr na fila — levam uma chave de idempotência: o servidor executa uma repetição só uma vez e responde com o primeiro resultado, então nenhuma mensagem ou conversa sai duplicada.
  - Parar começa a girar assim que você clica. Ele só para o turno em que você clicou: se esse turno já terminou e a próxima mensagem da fila começou, ela continua.
  - Um modo trocado antes de enviar vai junto com a mensagem, economizando uma ida e volta.
  - Intervir e pôr na fila limpam a caixa de mensagem na hora; uma mensagem que não chegou volta para a caixa, com imagens e citações.
  - Criar ou bifurcar uma conversa não recarrega mais a lista inteira de conversas.
- Medido (mesmo link): permissão aprovada até o cartão sumir 0,42 s → 5 ms; renomear 0,49 s → 0,06–0,09 s; excluir 0,45 s → 0,07–0,2 s; reação do botão Parar 0,46 s → 0,03–0,07 s.
- Texto em ritmo constante: numa conexão lenta, a resposta aparece no ritmo em que vem chegando ultimamente, um pouco atrás. Quanto atrás é definido pela pausa recente mais longa desse link (no máximo 1,5 s). Numa conexão estável nada fica retido, como antes. Antes de aparecer um cartão de ferramenta, um pedido de permissão ou o fim do turno, todo o texto retido é mostrado primeiro, então a ordem nunca muda. Medido no mesmo link: mediana do intervalo entre atualizações do texto 100 → 34–38 ms, percentil 95 190–214 → 66–100 ms. Desative em Configurações → Aparência → Texto em streaming suave; vale só para este dispositivo.

</details>

<details>
<summary><strong>Aparece em andamento quando o Claude Code continua sozinho</strong>: detalhes</summary>
<br/>

- A versão oficial transmite ao vivo os turnos iniciados pelo Codex (desde a 0.51.0, como continuações de `/goal`), Kimi Code (desde a 0.52.0) e Grok, mas um turno que o Claude Code retoma sozinho após um comando em segundo plano (`run_in_background`), um Monitor ou um subagente em segundo plano ainda deixava a conversa como encerrada (Revisão), sem botão de parar nem notificação.
- Esta versão trata esse turno do Claude Code como qualquer outro: a conversa vai para Em andamento, a aba e a barra lateral mostram que está rodando e o campo oferece Parar; ao terminar marca para revisão, notifica e envia a fila.
- O conteúdo continua sendo lido ao vivo da transcrição do Claude Code. O botão Parar na linha da tarefa em segundo plano faz o mesmo que o do campo de mensagem. Requer claude-agent-acp 0.97.0 ou mais recente (inclui 0.118.1).
- Uma mensagem enviada durante esse turno encerra o turno primeiro e segue para o Claude Code, que a incorpora ao turno em execução para responder.
- Nos turnos autônomos do Codex, Grok e Kimi Code, a versão oficial muda apenas a conexão para ativa; esta versão também muda o status da conversa para Em andamento na barra lateral e na aba.

</details>

<details>
<summary><strong>Atualizações no Mac sem avisos repetidos do chaveiro</strong></summary>
<br/>

- Na primeira atualização, o macOS pode pedir permissão para copiar credenciais antigas. Os originais ficam intactos. Se um item for negado ou estiver ilegível, insira-o novamente nas configurações de costume ou faça login de novo.
- O banco criptografado e sua chave separada ficam restritos ao usuário atual do macOS e não entram no backup nem na sincronização do Codeg. Programas que rodam como esse usuário e podem ler os dois arquivos ainda conseguem acessar as credenciais. Outras plataformas, configurações de provedores e logins dos agentes não mudam.

</details>

<details>
<summary><strong>Ramificar para outro agente</strong></summary>
<br/>

- Clique com o botão direito na conversa da barra lateral e escolha «Ramificar para outro agente». O Codeg cria uma sessão independente no formato nativo do agente de destino e a abre com as mensagens existentes. O campo de entrada fica vazio e a próxima mensagem continua o histórico.
- A conversa original, o diretório de trabalho e as alterações sem commit permanecem. A ramificação copia as mensagens salvas do usuário e do assistente e as imagens compatíveis. A ramificação mostra os cartões de ferramentas do original. O agente de destino recebe esses registros como texto, e os mais antigos apenas com o início e o fim. Raciocínio assinado, tarefas em andamento, fila e permissões ficam no original.
- A ramificação roda em segundo plano com progresso e cancelamento. Se uma sessão longa tiver um resumo de compactação legível, o agente continua com esse resumo e as mensagens seguintes. O histórico completo permanece disponível.
- [Guia em chinês sobre ramificações entre agentes](../cross-agent-forks.md)

</details>

### Recursos incorporados do projeto original

<table>
  <tr>
    <td width="50%" valign="top">🧩 <strong>Extensões</strong><br/>Gerencie painéis, temas, comandos e ferramentas de agentes pelo Harness.</td>
    <td width="50%" valign="top">🤖 <strong>Assistentes pessoais</strong><br/>Um assistente com configuração e memória próprias pode delegar tarefas, acompanhar PRs e resumir o progresso.</td>
  </tr>
  <tr>
    <td width="50%" valign="top">📡 <strong>Acesso remoto e relays</strong><br/>Configurações → Acesso remoto reúne o serviço web (acesso direto) e os relays numa só página: um celular ou outro computador chega a este pelo relay hospedado do SpaceRing ou por um próprio, pareado por QR code, sem IP público.</td>
    <td width="50%" valign="top">📱 <strong>Interface para celular</strong><br/>Celulares e tablets abrem por padrão uma interface dedicada em <code>/mobile</code>: abas Sessões, Assistente, Tarefas e Configurações na parte de baixo, configurações organizadas para o celular e lista e detalhe lado a lado num tablet largo.</td>
  </tr>
  <tr>
    <td colspan="2" valign="top">🏝️ <strong>Layout em ilhas no desktop</strong><br/>O espaço de trabalho no desktop é desenhado como ilhas arredondadas, com espaçamento Compacto ou Amplo em “Espaçamento entre ilhas”, em Configurações → Aparência; o controle de raio dos cantos agora vale para todos os cantos. Conversas não lidas mostram um ícone azul na barra lateral, a barra de status fica só com os ícones quando falta espaço, e a página de nova conversa não mostra mais os cartões de modo “Desenvolvimento / Escritório”.</td>
  </tr>
</table>

<details>
<summary><strong>Extensões</strong></summary>

As extensões ficam ativadas por padrão. Você pode desativá-las nos recursos experimentais em Configurações → Geral. Confira a origem e as permissões antes de instalar. Os hooks funcionam com a fila de mensagens no servidor desta versão, que ainda pode ser pausada e retomada.

- [Extensões](../extensions.md)
- [SDK](https://docs.codeg.app/reference/extensions/)

</details>

<details>
<summary><strong>Assistentes pessoais</strong></summary>

Um assistente com configuração e memória próprias pode delegar tarefas, acompanhar PRs e resumir o progresso.

- [Assistentes pessoais](https://docs.codeg.app/guide/assistants)
- [Preferências](https://docs.codeg.app/guide/assistant-preferences)

</details>

<details>
<summary><strong>Acesso remoto e relays</strong></summary>

- Desativado por padrão. O relay hospedado do SpaceRing (<code>relay.codeg.app</code>) só é usado depois que você entra numa conta SpaceRing e escolhe uma região em Configurações → Acesso remoto; também dá para usar só o seu próprio relay ([guia de hospedagem](../relay-hosting.md)). Um relay apenas repassa tráfego criptografado de ponta a ponta e não consegue lê-lo.
- Um dispositivo novo escaneia um QR code ou cola um link de pareamento, e só entra depois que você confere o código e o autoriza neste computador; um dispositivo que entrou por um relay não pode gerenciar o próprio acesso remoto. O acesso direto agora dá a cada navegador seu próprio token, e você pode removê-los um a um na lista de dispositivos.
- As melhorias de transporte desta versão (frames de eventos comprimidos e divididos, requisições em lote, botões instantâneos) continuam funcionando pelo túnel do relay.
- O projeto original também publica apps nativos para iOS/Android e um gateway de notificações push. Este repositório não publica esses apps e mantém a própria assinatura e os próprios endereços de atualização; o código deles fica no repositório com a sincronização e não entra nos builds de desktop nem de servidor.

</details>

<details>
<summary><strong>Interface para celular</strong></summary>

- Um navegador no celular ou tablet vai para <code>/mobile</code> por padrão; o espaço de trabalho no desktop oferece a troca com um aviso de uma linha. Todas as páginas de Configurações abrem dentro da aba Configurações do celular, incluindo as páginas Tradução e Geração de imagens desta versão.
- As abas da interface do celular não são gravadas nas abas abertas compartilhadas, então nunca mudam as abas do seu computador; “Sincronizar abas de conversa entre janelas” só vale para as janelas do desktop.
- As interações de celular que esta versão adicionou à interface web (toque longo para selecionar texto, intervir e pôr na fila, a próxima mensagem sugerida) continuam funcionando ali. A próxima mensagem sugerida agora é aceita com Espaço (ou Tab) tanto no computador quanto no celular.

</details>

<details>
<summary><strong>Atualizações e correções de agentes</strong></summary>

O adaptador do Claude Code passa para 0.118.1 e o do Codex para 2.16.1; Antigravity 1.6.1, OpenCode 2.6.6, Cline, Hermes, CodeBuddy, Grok, Qoder, ZCode e Command Code também foram atualizados, e as imagens dos prompts voltam a ser lidas corretamente no Kimi Code 2.10.1 e no Cursor. As opções de variáveis de ambiente de um agente personalizado agora seguem a CLI que ele realmente executa, e o TRAE CLI ganha uma chave de modo Max (contexto de 1M) no campo de mensagem. Outras correções: um campo de senha no macOS não bloqueia mais os métodos de entrada CJK; o clique do meio no Linux cola a seleção PRIMARY; caracteres UTF-8 divididos entre leituras do terminal não saem mais corrompidos; consultas a várias tarefas delegadas são agrupadas numa só linha; e os assistentes pessoais não encerram mais uma rodada enquanto há trabalho em segundo plano, e retiram pedidos de aprovação que deixaram de valer.

</details>

### Publicação

|  | Esta versão | Versão oficial |
| --- | --- | --- |
| Downloads e atualizações | [Releases](https://github.com/keh4l/codeg/releases) deste repositório, assinadas com a chave própria deste fork | Releases de [spacering-net/codeg](https://github.com/spacering-net/codeg/releases) |
| Versão | Numeração independente após `0.53.0-1` | ex.: `0.33.0` |
| Notarização no macOS | Não; é preciso permitir uma vez na primeira abertura (veja [Instalação](#instalação)) | Sim |
| Imagem Docker | Não | Sim |

As atualizações nunca se cruzam: esta versão nunca atualiza para uma versão oficial, nem uma versão oficial para esta. A branch `main` deste repositório é a principal para desenvolvimento e lançamentos.

## Instalação

### Desktop

Baixe o instalador mais recente em [Releases](https://github.com/keh4l/codeg/releases/latest):

| Sistema | Instalador |
| --- | --- |
| macOS (Apple Silicon ou Intel) | `.dmg` |
| Windows (x64 ou ARM64) | `-setup.exe` |
| Linux | `.deb`, `.rpm` ou `.AppImage` |

Ele é instalado como o mesmo app do Codeg oficial: substitui o oficial e mantém suas conversas e configurações.

> [!NOTE]
> No macOS, se na primeira abertura aparecer que o app está danificado ou não pode ser aberto, execute o comando abaixo uma vez, ou permita-o em Ajustes do Sistema → Privacidade e Segurança:
>
> ```bash
> xattr -cr /Applications/codeg.app
> ```

### Servidor

Linux ou macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/keh4l/codeg/main/install.sh | bash
CODEG_STATIC_DIR=/usr/local/share/codeg/web codeg-server
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/keh4l/codeg/main/install.ps1 | iex
$env:CODEG_STATIC_DIR="$env:LOCALAPPDATA\codeg\web"; codeg-server
```

Ambos instalam a partir das versões deste repositório, e o atualizador embutido do servidor também as usa.

### Voltar para a versão oficial

> [!WARNING]
> Faça antes um backup dos seus dados do Codeg. Esta versão adiciona migrações de banco de dados que a versão oficial não tem (as tabelas da tradução, entre outras), e uma versão oficial pode se recusar a iniciar com os mesmos dados.

## Documentação

Para recursos, configuração e uso, veja o [README](https://github.com/spacering-net/codeg/blob/main/docs/readme/README.pt.md) oficial e [docs.codeg.app](https://docs.codeg.app). Eles descrevem a versão oficial; as diferenças estão acima.

## Licença e agradecimentos

Apache-2.0, veja [LICENSE](../../LICENSE). O Codeg é criado por [xintaofei](https://github.com/xintaofei) e seus colaboradores; esta versão apenas acrescenta a ele. O Codeg se apoia no [Agent Client Protocol](https://agentclientprotocol.com), [Superpowers](https://github.com/obra/superpowers), [OfficeCLI](https://github.com/iOfficeAI/OfficeCLI) e [scientific-agent-skills](https://github.com/K-Dense-AI/scientific-agent-skills).
