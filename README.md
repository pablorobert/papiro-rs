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

## Limitações do fulgur

Valem para a versão 0.46.0 com o motor Raikiri, que é experimental. A versão está fixada no
`Cargo.toml`; ao atualizar, gere os exemplos de novo e revise esta lista.

### Tabelas

| Problema | O que fazer |
|---|---|
| Com `border-collapse: collapse`, a borda superior do `<thead>` repetido no topo da página seguinte sai com metade da largura; se a borda for grossa, o cabeçalho ainda cobre parte da primeira linha. | Usar borda fina: com 1px quase não se nota. |
| O fundo de um `<tr>` cobre a célula com `rowspan` vinda de linha anterior ([#986](https://github.com/fulgur-rs/fulgur/issues/986)). | Pôr o fundo nas células, não na linha. |

### Fontes

| Problema | O que fazer |
|---|---|
| Toda família genérica usa a mesma fonte: `serif` e `monospace` sozinhos saem em Liberation Sans. | Escrever `"Times New Roman", serif`. Para largura fixa, usar `@font-face`. |
| De várias regras `@font-face` com a mesma `font-family`, só a última vale; negrito e itálico se perdem. | Dar um nome a cada variante (`Grifo`, `Grifo Negrito`). |

### Cabeçalho e rodapé de página

| Problema | O que fazer |
|---|---|
| Um elemento `position: running()` herda o alinhamento de onde está no documento, não o da caixa de margem. | Declarar `text-align` no próprio elemento. |

### Outras

- Imagem de CSS (`background-image`) que não é encontrada é ignorada, sem erro.
- O texto copiado ou extraído do PDF pode sair fora de ordem: uma caixa `inline-block` vem antes da
  linha que a precede. O visual não é afetado.
- Não encontramos opção para gerar PDF/A, só PDF/UA, que o papiro ainda não expõe.
- Sem CSS que diga o contrário, a página tem margem de 2 cm e a letra é sem serifa. O openhtmltopdf e
  o Flying Saucer usam 0,5 polegada e Times. Para um template vindo deles sair parecido:

  ```css
  @page { size: A4; margin: 0.5in; }
  body { font-family: "Times New Roman", serif; }
  ```

## Licenças

O código é [MIT](https://github.com/pablorobert/papiro-rs/blob/main/LICENSE). As fontes Liberation, em
`crates/core/fontes`, seguem a
[SIL Open Font License 1.1](https://github.com/pablorobert/papiro-rs/blob/main/crates/core/fontes/LICENSE).
