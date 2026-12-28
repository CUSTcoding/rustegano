# Rustegano

`rustegano` divide uma seed BIP39 em várias imagens PNG, JPG/JPEG, WebP ou SVG. Cada imagem contém uma parte cifrada da seed e é protegida pela sua própria password.

O modelo é **N-de-N**: para recuperar a seed, são necessárias todas as imagens pertencentes ao mesmo cofre e a password correspondente a cada uma. O ficheiro original não é alterado; o resultado é escrito numa pasta separada.

> **Importante:** o Rustegano é uma ferramenta experimental e não foi auditado por especialistas independentes. Não use como única cópia de uma seed, nem como substituto de um cofre seguro adequado ao seu modelo de risco.

## Índice

- [Recursos](#recursos)
- [Início rápido](#início-rápido)
- [Requisitos](#requisitos)
- [Compilar](#compilar)
- [Utilização](#utilização)
- [Requisitos das imagens](#requisitos-das-imagens)
- [Segurança e funcionamento](#segurança-e-funcionamento)
- [Boas práticas](#boas-práticas)
- [Limitações e riscos](#limitações-e-riscos)
- [Resolução de problemas](#resolução-de-problemas)

## Recursos

- Seeds BIP39 em inglês com 12 ou 24 palavras.
- Passphrase BIP39 opcional.
- De 3 a 32 imagens por cofre.
- Password mínima de 12 caracteres, uma por imagem e todas diferentes.
- Verificação sem exibir a seed.
- Recuperação com confirmação explícita antes de mostrar a seed e a passphrase.
- Suporte a PNG, JPG/JPEG e WebP.
- Suporte a SVG rasterizado automaticamente.
- Saídas sempre gravadas como PNG RGB/RGBA.

## Início rápido

```bash
# 1. Compilar
cargo build --release

# 2. Criar um cofre com 3 imagens
./target/release/rustegano create foto1.jpg foto2.png foto3.webp --out cofre/

# 3. Verificar o cofre sem revelar a seed
./target/release/rustegano verify cofre/foto1.png cofre/foto2.png cofre/foto3.png

# 4. Recuperar depois de confirmação explícita
./target/release/rustegano recover cofre/foto1.png cofre/foto2.png cofre/foto3.png
```

Na criação, prepare:

1. Uma seed BIP39 válida em inglês, com 12 ou 24 palavras.
2. Uma passphrase BIP39 opcional.
3. Uma password diferente de pelo menos 12 caracteres para cada imagem.

A criação é cancelada se uma imagem estiver demasiado pequena, uma saída já existir ou uma password não cumprir os requisitos.

## Requisitos

- Rust 1.85 ou superior.
- Para criação e recuperação: um terminal que suporte a introdução oculta de passwords.

## Compilar

```bash
cargo build --release
```

O executável será criado em `target/release/rustegano`.

Para executar os testes:

```bash
cargo test
```

## Utilização

A ordem das imagens não é relevante durante a recuperação ou verificação, desde que cada password seja fornecida na mesma posição correspondente à imagem.

Consulte a ajuda integrada a qualquer momento:

```bash
./target/release/rustegano --help
./target/release/rustegano create --help
./target/release/rustegano verify --help
./target/release/rustegano recover --help
```

### Convenção de nomes

Cada ficheiro de saída usa o nome base da imagem original e a extensão `.png`:

| Entrada | Saída |
|---|---|
| `familia.jpg` | `familia.png` |
| `pais2.jpeg` | `pais2.png` |
| `logotipo.svg` | `logotipo.png` |

Os nomes devem continuar únicos dentro da pasta de saída. Por exemplo, `foto.jpg` e `foto.png` não podem ser usados na mesma operação porque ambas gerariam `foto.png`.

### Criar um cofre

```bash
./target/release/rustegano create foto1.png foto2.png foto3.png --out cofre/
```

O comando pede, nesta ordem:

1. Quantidade da seed: 12 ou 24 palavras.
2. Seed BIP39 em inglês, visivelmente, para revisão.
3. Confirmação escrita como `SIM`.
4. Passphrase BIP39 de forma oculta, deixando apenas Enter se não existir, seguida da repetição para confirmação.
5. Uma password diferente para cada imagem, de forma oculta, repetida para confirmação.

A passphrase do BIP39 é distinta das passwords individuais das imagens.

As cópias modificadas são guardadas em `cofre/`. A pasta de destino deve existir ou pode ser criada automaticamente, mas nenhum ficheiro de saída pode já existir ou estar repetido. Depois de criar os ficheiros, a aplicação testa automaticamente a recuperação a partir deles.

Exemplo:

```bash
./target/release/rustegano create a.png b.png c.png d.png --out cofres/familia/
```

Ao executar `-c/--create`, a aplicação primeiro apresenta:

```text
Escolhe o tamanho da seed:
  1 - 12 palavras
  2 - 24 palavras
Opção:
```

Depois pede as palavras visivelmente, mostra exatamente o texto digitado e pergunta se está correto. A criação só continua após escrever `SIM`.

```text
Seed digitada: abandon abandon ... about
A seed está correta? Escreve SIM para continuar ou NÃO para repetir:
```

A criação pede nesta ordem:

1. A quantidade da seed: 12 ou 24 palavras.
2. A seed BIP39 em inglês, visivelmente, para revisão.
3. Confirmação escrita como `SIM`.
4. A passphrase BIP39, deixando apenas Enter se não existir.
5. Uma password diferente para cada imagem, repetida para confirmação.

### Verificar um cofre

```bash
./target/release/rustegano verify cofre/a.png cofre/b.png cofre/c.png
```

A verificação:

- Recupera os dados apenas em memória.
- Não mostra a seed.
- Confirma se o conjunto de imagens, as passwords e o formato são válidos.

### Recuperar a seed

```bash
./target/release/rustegano recover cofre/a.png cofre/b.png cofre/c.png
```

A aplicação pede as passwords e, antes de revelar a seed, pergunta:

```text
A seed vai aparecer no ecrã. Escreve MOSTRAR para continuar:
```

Escreva `MOSTRAR` exatamente para continuar. Se não houver passphrase, apenas a seed será exibida.

## Sintaxe direta

Além dos subcomandos descritos abaixo, pode usar flags diretas inspiradas em ferramentas como o Nmap:

| Ação | Comando direto | Subcomando equivalente |
|---|---|---|
| Criar | `rustegano -c IMG1 IMG2 IMG3 -o PASTA` | `rustegano create IMG1 IMG2 IMG3 --out PASTA` |
| Verificar | `rustegano -v IMG1 IMG2 IMG3` | `rustegano verify IMG1 IMG2 IMG3` |
| Recuperar | `rustegano -r IMG1 IMG2 IMG3` | `rustegano recover IMG1 IMG2 IMG3` |

Opções disponíveis:

- `-c, --create IMAGEM...`: cria um cofre com 3 a 32 imagens PNG, JPG/JPEG, WebP ou SVG.
- `-v, --verify IMAGEM...`: verifica um cofre sem mostrar a seed.
- `-r, --recover IMAGEM...`: recupera o cofre após confirmação.
- `-o, --out PASTA`: pasta de saída, obrigatória com `-c/--create`.

Use apenas uma ação por comando:

```bash
./target/release/rustegano -c a.png b.png c.png -o cofre/
./target/release/rustegano -v cofre/a.png cofre/b.png cofre/c.png
./target/release/rustegano -r cofre/a.png cofre/b.png cofre/c.png
```

## Requisitos das imagens

A entrada pode ser:

- PNG;
- JPG ou JPEG;
- WebP;
- SVG.

JPEG, PNG e WebP são decodificados como RGBA de 8 bits. SVG é rasterizado automaticamente em até 512 pixels no lado maior, com dimensão mínima prática de 64 pixels em cada eixo. Os formatos aceites precisam de capacidade suficiente para armazenar o payload: aproximadamente pelo menos 2280 canais RGB, por exemplo `30 x 76`, `32 x 32` ou uma imagem maior.

Os canais alfa não são usados para esconder dados. Os ficheiros originais não são modificados. Todas as cópias criadas pelo programa são gravadas como PNG, mantendo o nome base da imagem original; por exemplo, `foto.jpg` gera `foto.png` na pasta de saída.

## Segurança e funcionamento

### Proteção das partes

Para cada imagem:

1. É gerado um salt aleatório de 16 bytes.
2. A password é derivada com Argon2id:
   - 128 MiB de memória;
   - custo de tempo `3`;
   - paralelismo `1`.
3. O conteúdo da imagem é cifrado com AES-256-GCM.

### Divisão da seed

Uma chave aleatória é usada para cifrar a seed e a passphrase BIP39. A chave é depois dividida em partes por XOR. Todas as partes são necessárias para reconstruí-la. Cada parte é guardada dentro de uma imagem diferente.

Um cofre contém metadados mínimos usados para verificar que as imagens pertencem ao mesmo conjunto, mas não contém a seed em texto claro.

### Formato v1

O formato persistido em cada imagem é:

```text
salt(16) | nonce(12) | AES-256-GCM(corpo)

corpo:
  vault_id(16)
  número de imagens(1)
  índice da imagem(1)
  share(32)
  seed_nonce(12)
  seed cifrada
```

Os parâmetros criptográficos e a estrutura fazem parte do formato v1. Alterá-los pode tornar cofres antigos ilegíveis.

Os ficheiros são gravados com a técnica LSB sequencial: os bits menos significativos dos canais RGB são substituídos pelos bits do payload. Não são usados identificadores em claro para localizar os dados.

## Boas práticas

- Teste primeiro com uma seed sem fundos ou com uma seed descartável.
- Guarde cópias independentes de todas as imagens e passwords.
- Distribua as cópias e passwords por locais separados quando quiser reduzir risco de acesso simultâneo.
- Não mantenha uma cópia desprotegida da seed na mesma máquina ou pasta que o cofre.
- Guarde o programa e os cofres em dispositivos confiáveis.
- Envie as imagens como ficheiros, não por galerias ou apps que possam recomprimir PNG.
- Apague ou proteja os ficheiros originais quando a segurança depender de as cópias modificadas não poderem ser comparadas com eles.
- Execute em um computador offline e limpo sempre que fizer a recuperação.

## Limitações e riscos

- Perder ou alterar uma imagem torna o cofre irrecuperável.
- Esquecer uma password torna o cofre irrecuperável.
- Usar repetidamente o mesmo conjunto de imagens não é suportado como arquivo incremental.
- A substituição sequencial dos LSB pode ser detetada por análise estatística.
- Recompressão, conversão de formato ou edição da imagem pode destruir os dados embutidos.
- Metadados e metadados de transferência podem revelar que um ficheiro foi tratado ou compartilhado.
- Comparar um original com a cópia modificada revela exatamente quais bits foram alterados.
- Zeroization protege parte da memória, mas não cobre páginas já trocadas para disco, dumps ou um sistema comprometido.
- O projeto não foi auditado por especialistas independentes.
- Não é uma proteção contra malware, keyloggers, dispositivos físicos comprometidos ou adversários com acesso ao sistema durante a recuperação.

## Resolução de problemas

### `conjunto de imagens incompleto`

O pedido foi iniciado com menos de 3 imagens ou com um número incompatível de passwords.

### `são necessárias entre 3 e 32 imagens`

A criação aceita apenas de 3 a 32 imagens.

### `cada password precisa de pelo menos 12 caracteres`

Aumente o comprimento de todas as passwords.

### `as passwords têm de ser todas diferentes`

Cada imagem deve ter uma password distinta.

### `password errada, imagem alterada ou sem cofre`

Confirme a password, o ficheiro correto e a integridade da imagem. Também pode indicar que o ficheiro não pertence ao cofre esperado.

### `as imagens pertencem a cofres diferentes`

O conjunto mistura imagens criadas por operações independentes.

### `o cofre exige N imagens; recebidas M`

O conjunto usado na recuperação contém um número diferente do número configurado na criação.

### `imagem demasiado pequena`

Use uma imagem maior ou um SVG com dimensões maiores, com canais RGB suficientes.

### `formato não suportado; use PNG, JPG, JPEG, WebP ou SVG`

Use apenas PNG, JPG/JPEG, WebP ou SVG com uma extensão reconhecida.
