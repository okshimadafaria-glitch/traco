# Receitas Visuais — Traço Desktop

## Paleta Oficial (preservada de `crates/traco-app/src/theme.rs`)

### Modo Escuro
- Fundo (`background`): `#111318`
- Superfície (`surface`): `#1A1C23`
- Superfície elevada (`surface_variant`): `#232630`
- Borda sutil (`outline_variant`): `#282B36` (1 px hairline)
- Borda de foco/hover (`outline`): `#343846`
- Acento primário (`primary`): `#5B7CFF` (`on_primary`: `#FFFFFF`)
- Container primário (`primary_container`): `#253159` (`on_primary_container`: `#E0E7FF`)
- Texto principal (`on_surface`): `#EDEEF3`
- Texto secundário (`on_surface_variant`): `#989FAD`
- Barra superior editor (`top_bar`): `#17191F`
- Sub-barra editor (`sub_bg`): `#121419`

### Modo Claro
- Fundo (`background`): `#F4F5F8`
- Superfície (`surface`): `#FFFFFF`
- Superfície elevada (`surface_variant`): `#ECEDF4`
- Borda sutil (`outline_variant`): `#E2E6F0` (1 px hairline)
- Borda de foco/hover (`outline`): `#CFD4E0`
- Acento primário (`primary`): `#4361EE` (`on_primary`: `#FFFFFF`)
- Container primário (`primary_container`): `#E0E6FF` (`on_primary_container`: `#14215C`)
- Texto principal (`on_surface`): `#181A20`
- Texto secundário (`on_surface_variant`): `#5C6373`

## Tipografia

- **Display / Títulos:** `Satoshi` (Bold / Medium)
- **Corpo / UI:** `Switzer` (Regular / Medium)
- **Monospace (cronômetro, caminhos, diagnóstico):** fonte monospace tabular
- **Escala:** `11.5px` (metadado/badge), `12.5px` (botão/input), `13px` (item sidebar/corpo), `13.5px` (título de card), `15px` (seção), `21px` (título da página). Máximo 2 pesos por tela.

## Escalas de Espaçamento e Raios

- **Espaçamento (múltiplos de 4):** `4, 8, 12, 16, 20, 24, 32 px`.
- **Raios:** `6 px` (badges, botões de toolbar, inputs internos), `8 px` (botões, itens de sidebar, capa interna), `10 px` (cards de pasta e caderno, cards de configuração), `12 px` (janelas/modais).

## Componentes-chave

- **Sidebar (232 px):** topo de 48 px alinhado ao breadcrumb, item ativo com fundo tonal `surface_variant` (não azul saturado), seções em Sentence case, contadores em badge tabular discreto à direita.
- **Abas de filtro:** texto limpo + indicador inferior de `2 px` em `primary` na aba ativa.
- **Botões:** Primário (`primary`, 1 por contexto), Secundário (`surface` + borda `1 px` `outline_subtle`), Ghost/Toolbar (transparente em repouso, `surface_variant` no hover, `primary` só quando ativo).
- **Card de Pasta:** `surface` + borda `1 px`, hover em `surface_variant` + `outline`, silhueta de pasta em `primary`, título + contagem de cadernos, clique direito para Abrir / Renomear / Excluir.
