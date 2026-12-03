# Gosto do Projeto — Traço Desktop

## Papel das telas

- **Biblioteca:** Esta tela existe para localizar, organizar (pastas e cadernos) e retomar ou criar um caderno rapidamente no PC. Ela não é um painel de cartões gigantes de ação rápida nem o lugar do cronômetro.
- **Editor:** Esta tela existe para escrever, desenhar e revisar páginas com foco máximo na folha. A barra de ferramentas deve ser silenciosa no repouso e precisa quando acionada.
- **Configurações:** Esta tela existe para ajustar preferências do aplicativo em categorias claras de 2 colunas, sem empilhar controles em uma lista longa de celular.

## Escolhas aprovadas

- **Linguagem visual:** Desktop calmo e preciso (inspirado na gramática visual da referência `D:\traço\tracorefs\HUxzl4mXEAAkpuf.jpg`), mantendo **100% da paleta oficial do Traço** (modos Escuro e Claro).
- **Tipografia:** **Satoshi** (títulos/display) + **Switzer** (UI e corpo), com algarismos tabulares para contagens e cronômetro.
- **Documentos (estilo explorador):** Na visão `Documentos`, pastas aparecem junto com cadernos soltos (sem pasta). Entrar em uma pasta atualiza o breadcrumb (`Documentos / Pasta`) e exibe os cadernos dela.
- **Ações de pasta na sidebar e na grade:** Ações destrutivas e secundárias (renomear, excluir) ficam no **menu de contexto (clique direito)**, nunca expostas como `×` repetido em cada linha.
- **Configurações em 2 colunas:** Navegação de categorias à esquerda (*Aparência*, *Caneta e Escrita*, *Toque e Palma*, *Cronômetro*, *Armazenamento*, *Avançado*) e conteúdo à direita.
- **Barra superior do Editor:** Manter os ícones vetoriais próprios do Traço (sem trocar por rótulos de texto), usando estilo flat silencioso em repouso, hover sutil e destaque em `primary` apenas na ferramenta ativa.

## Vetos do projeto

- Sem cartões gigantes de ação rápida (`QuickActionStrip`) empilhados no topo da Biblioteca.
- Sem ícones presos em quadrados tingidos em estado inativo na barra do Editor.
- Sem subtítulos explicando o óbvio (*"Abrir folha A4 em 1 toque"*, *"Caneta, palma e cronômetro"*).
- Sem copiar categorias, métricas, gráficos ou botões de CRM da imagem de referência (uso estrito como referência de estilo, ritmo, cards, tipografia e sidebar).
- Sem sombras pesadas ou degradês decorativos.
