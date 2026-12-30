# papiro

Gera PDF a partir de um template HTML/CSS com `${placeholders}` e um JSON com os dados. Não usa
navegador nem Java: o motor é o [fulgur](https://github.com/fulgur-rs/fulgur), em Rust.

Projeto em desenvolvimento: a API ainda pode mudar entre versões `0.x`.

## Uso

Pela linha de comando:

```sh
cargo install papiro
papiro template.html dados.json -o saida.pdf
```

Há templates prontos para testar em
[`exemplos`](https://github.com/pablorobert/papiro-rs/tree/main/exemplos).

- Sem `-o`, o PDF é gravado em `output.pdf`; com `>` ou `|`, vai para a saída padrão.
- Com `-` no lugar do JSON, os dados vêm da entrada padrão e não precisam ser gravados em disco:
  `papiro template.html - < dados.json > saida.pdf`.
- `--html` grava o template preenchido sem passar pelo motor, o que ajuda a depurar.

Como biblioteca, com `cargo add papiro-core serde_json`:

```rust
let dados: serde_json::Value = serde_json::from_str(&json)?;
let html = papiro_core::preencher(&template, &dados)?;
let pdf = papiro_core::gerar_pdf(&html, Path::new("pasta/do/template"))?;
```

## Template

| Sintaxe | Resultado |
|---|---|
| `${campo}` | texto, com o HTML escapado |
| `${dragao.nome}` | campo aninhado |
| `${campo \| html}` | HTML cru; quem monta o JSON responde pela limpeza |
| `$${campo}` | sai literalmente `${campo}` |

- `null` vira vazio. Campo ausente, lista ou objeto é erro, com a linha do template.
- As mensagens de erro nunca mostram valores do JSON, que podem ser dados pessoais.
- Não há laço nem condicional: monte as linhas de uma tabela, por exemplo, e passe com `| html`
  (veja `exemplos/nave`).

CSS externo e imagens são lidos da pasta do template e suas subpastas. Nada fora dela é lido, nem da
rede. Imagem também pode vir no JSON como data URI.

Um `<img>` sem `src`, não encontrado ou corrompido é erro, com a posição da imagem no documento. Se a
imagem for opcional, passe a tag inteira com `| html`.

## Fontes

As fontes do sistema não são usadas, para o PDF não depender do que está instalado na máquina. Duas
famílias vêm embutidas:

| No CSS | No PDF |
|---|---|
| `Arial`, `Helvetica` | Liberation Sans |
| `"Times New Roman"`, `Times`, `Georgia` | Liberation Serif |
| qualquer outra | Liberation Sans |

As larguras das letras são as mesmas de Arial e Times New Roman, então as quebras de linha se mantêm.
Georgia tem outro desenho e outras larguras.

Para usar outra fonte, ponha o arquivo na pasta do template:

```css
@font-face { font-family: Grifo; src: url(grifo.ttf); }
```

## Limitações

O motor de PDF ainda é experimental. O que mais pode atrapalhar:

- em tabela com `rowspan`, ponha a cor de fundo nas células, não no `<tr>`;
- dê um nome de família diferente a cada variante de `@font-face` (normal, negrito, itálico);
- não há PDF/A.

A lista completa, com o que fazer em cada caso, está em
[LIMITACOES.md](https://github.com/pablorobert/papiro-rs/blob/main/LIMITACOES.md).

## Licenças

O código é [MIT](https://github.com/pablorobert/papiro-rs/blob/main/LICENSE). As fontes Liberation, em
`crates/core/fontes`, seguem a
[SIL Open Font License 1.1](https://github.com/pablorobert/papiro-rs/blob/main/crates/core/fontes/LICENSE).
