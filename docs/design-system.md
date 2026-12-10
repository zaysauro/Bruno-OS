# BRUNO UI — Design System

Fonte da verdade: [`branding/palette.json`](../branding/palette.json) (tokens) e
[`desktop/shell/qml/BrunoUI/Theme.qml`](../desktop/shell/qml/BrunoUI/Theme.qml)
(singleton QML que os aplicativos importam com `import BrunoUI`).
O esquema KDE [`branding/themes/BrunoDark.colors`](../branding/themes/BrunoDark.colors)
aplica a mesma paleta aos aplicativos Qt/KDE comuns.

*Source of truth for colours, type, radii and glass. English summary at the end.*

## Cores

| Token (palette.json) | Theme.qml | Hex | Uso |
|---|---|---|---|
| navy-950 | `navy950` | `#060B1A` | fundo mais profundo, splash |
| navy-900 | `navy900` | `#0A1128` | fundo de janela |
| navy-800 | `navy800` | `#111A3A` | superfícies, base do vidro |
| navy-700 | `navy700` | `#1A2550` | campos, hover de lista |
| navy-600 | `navy600` | `#26336A` | bordas fortes, separadores |
| electric-500 | `electric` | `#2E8BFF` | ação primária, foco, seleção |
| electric-400 | `electricLight` | `#5AA4FF` | hover da ação primária, links |
| cyan-400 | `cyan` | `#38D5FF` | início do gradiente, destaques |
| violet-500 | `violet` | `#8B5CF6` | IA / BRUNO AI, fim do gradiente |
| violet-400 | `violetLight` | `#A78BFA` | estados secundários da IA |
| text-primary | `text` | `#E8ECF8` | texto principal |
| text-secondary | `textSecondary` | `#8E9AC0` | legendas, metadados |
| text-disabled | `textDisabled` | `#56608A` | desabilitado |
| success / warning / danger | `success` `warning` `danger` | `#34D399` `#FBBF24` `#F87171` | estados |

Gradiente da marca: `#38D5FF → #2E8BFF → #8B5CF6` (logo, barra de progresso, destaques).
Azul elétrico = ação e foco; violeta = identidade da IA. O botão primário (`BrunoButton { primary: true }`) usa o gradiente azul→violeta; botões secundários usam vidro.

## Vidro (glassmorphism)

- Preenchimento `rgba(17,26,58,0.62)` (`Theme.glass`), borda 1 px `rgba(255,255,255,0.08)` (`Theme.glassBorder`).
- Desfoque 24 px — no Plasma vem do efeito *Blur* do KWin (`blurEnabled=true` em `branding/themes/xdg/kwinrc`); em QML puro o `GlassPanel` só usa a translucidez.
- Vidro apenas sobre fundos com conteúdo (wallpaper, dock, painéis flutuantes). Dentro de janelas, use superfícies sólidas `navy800`.

## Tipografia

- Família: **Inter** (`Theme.font`); monoespaçada: **JetBrains Mono** (`Theme.mono`), com fallback Source Code Pro.
- Escala: 12 · 14 · 16 · 20 · 24 · 32 · 48 px. Corpo de texto 14–16; `Heading` usa 24/32.

## Forma e movimento

| Token | Valor | Uso |
|---|---|---|
| `radiusSmall` | 8 | botões, badges, campos |
| `radiusMedium` | 14 | cartões, painéis |
| `radiusLarge` | 22 | dock, diálogos grandes |
| window | 12 | cantos de janela (Aurorae/KWin) |
| `spacing` | 12 | unidade de espaçamento (múltiplos de 4 para ajustes) |
| `animFast` / `animNormal` | 120 / 220 ms | hover / transições de página |

## Componentes (`import BrunoUI`)

| Componente | Função |
|---|---|
| `Theme` | singleton com todos os tokens acima |
| `GlassPanel` | contêiner translúcido; `highlighted` troca a borda para azul |
| `BrunoButton` | botão secundário (vidro), `primary` (gradiente) ou `danger`; foco com borda azul |
| `BrunoLogo` | símbolo da marca em SVG |
| `Heading`, `Body` | texto com a escala tipográfica |
| `ProgressLine` | barra de progresso com o gradiente da marca |
| `Badge` | rótulo com cor `tone` (fundo 16 %, borda 50 %) |

## Regras de identidade

- Sem elementos que imitem Windows ou macOS: nada de botões “semáforo”, barra de menus global, menu Iniciar em grade.
- Dock centralizada com vidro e raio grande; ícones próprios em `branding/icons/`.
- Contraste mínimo WCAG AA: `text` sobre `navy900` ≈ 15.8:1, `textSecondary` sobre `navy900` ≈ 6.7:1.

## English summary

Tokens live in `branding/palette.json` and are exposed to QML through the `BrunoUI.Theme`
singleton. Electric blue marks actions and focus; violet is the AI accent; primary buttons use the blue→violet gradient. Glass panels are
62 % navy with an 8 % white border and a 24 px compositor blur. Inter is the UI typeface,
JetBrains Mono the monospace. Radii 8/14/22, base spacing 12, animations 120/220 ms.
