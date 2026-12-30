# Rustegano

`rustegano` divide uma seed BIP39 em várias imagens PNG RGB/RGBA. Cada parte é protegida por signatários e um quórum configurável.

O modelo é **limiar (t-of-p)**: um cofre possui entre 2 e 8 signatários, cada um protegido por uma password própria, e pode ser recuperado por qualquer conjunto com exatamente o quórum configurado. O ficheiro original não é alterado; o resultado é escrito numa pasta separada.

## Recursos

- Seeds BIP39 em inglês com 12 ou 24 palavras.
- Passphrase BIP39 opcional.
- De 3 a 32 imagens por cofre.
- De 2 a 8 signatários por cofre e quórum entre 2 e o número de signatários.
- Password gerada ou validada com 12 caracteres mínimos e força zxcvbn máxima.
- Signatários protegidos por passwords diferentes.
- Verificação sem exibir a seed.
- Recuperação com confirmação explícita antes de mostrar a seed e a passphrase.
- Entradas PNG RGB/RGBA de 8 bits.
- Saídas gravadas como PNG RGB/RGBA sem alterar os ficheiros originais.

No modelo atual, por exemplo, `--signatarios 5 --quorum 3` permite recuperar o cofre com qualquer combinação de 3 das 5 passwords. Todas as combinações possíveis de signatários são protegidas de forma independente no payload.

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

## Início rápido

```bash
# 1. Compilar
cargo build --release

# 2. Criar um cofre com 3 imagens, 4 signatários e quórum 3
./target/release/rustegano create foto1.png foto2.png foto3.png --out cofre/ --signatarios 4 --quorum 3

# 3. Verificar o cofre sem revelar a seed
./target/release/rustegano verify cofre/foto1.png cofre/foto2.png cofre/foto3.png

# 4. Recuperar depois de confirmação explícita
./target/release/rustegano recover cofre/foto1.png cofre/foto2.png cofre/foto3.png
```

Na criação, prepare:

1. Uma seed BIP39 válida em inglês, com 12 ou 24 palavras.
2. Uma passphrase BIP39 opcional.
3. Uma password diferente e forte para cada um dos signatários.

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

A ordem das imagens não é relevante. Na verificação ou recuperação, introduza exatamente o número de passwords correspondente ao quórum; a ordem das passwords pode ser qualquer uma das combinações válidas.

### Convenção de nomes

Cada ficheiro de saída usa o nome base da imagem original e a extensão `.png`:

| Entrada | Saída |
|---|---|
| `familia.png` | `familia.png` |
| `pais2.png` | `pais2.png` |

Os nomes devem continuar únicos dentro da pasta de saída.

### Criar um cofre

```bash
./target/release/rustegano create foto1.png foto2.png foto3.png --out cofre/ --signatarios 4 --quorum 3
```

A criação pede, nesta ordem:

1. A seed BIP39 em inglês de 12 ou 24 palavras, de forma oculta.
2. A passphrase BIP39 de forma oculta, deixando Enter se não houver.
3. Uma password forte e repetida para cada signatário.

A passphrase do BIP39 é distinta das passwords dos signatários. Use `rustegano password` para gerar uma password forte. As cópias são escritas em `--out` e a recuperação é testada a partir dos ficheiros antes da operação terminar.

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

## Sintaxe dos subcomandos

- `rustegano password`: gera uma password forte.
- `rustegano create IMAGEM... --out PASTA [--signatarios P] [--quorum M]`: cria um cofre com 3 a 32 imagens.
- `rustegano verify IMAGEM...`: tenta recuperar em memória com exatamente M passwords.
- `rustegano recover IMAGEM...`: recupera em memória e mostra os dados apenas após confirmação explícita.

Os argumentos válidos são: `--signatarios` entre 2 e 8 e `--quorum` entre 2 e o número de signatários. Os valores padrão são 3 signatários e quórum 2.

## Requisitos das imagens

A implementação atual aceita somente PNG RGB ou RGBA de 8 bits.

O payload atual contém 3.566 bytes por imagem. Para o armazenar por LSB sequencial são necessários pelo menos:

$$3.566 \times 8 = 28.528$$

canais RGB. Por exemplo, uma imagem de `95 x 101` possui 28.785 canais RGB e é suficiente. A presença de canal alfa não aumenta a capacidade, pois apenas os canais RGB são usados.

Os ficheiros originais não são modificados. Todas as cópias criadas pelo programa são gravadas como PNG, mantendo o nome base da imagem original.

## Segurança e funcionamento

### Proteção das passwords

Para derivar a chave de cada combinação de signatários:

1. São gerados 16 bytes de salt para o cofre.
2. As passwords normalizadas são ordenadas.
3. A entrada inclui o comprimento de cada password seguido do seu conteúdo.
4. A chave é derivada com Argon2id:
   - 256 MiB de memória;
   - custo de tempo `3`;
   - paralelismo `1`.
5. Cada combinação possível cifra a chave de dados com AES-256-GCM usando nonce fixo, pois uma chave protege uma única combinação.

### Modelo limiar

Para $p$ signatários e quórum $m$, o número de combinações protegidas é:

$$C(p,m) = \binom{p}{m}$$

Com o máximo `p = 8`, `m = 4`, existem:

$$C(8,4)=70$$

combinações. Por isso o formato mantém até 70 slots, o máximo necessário. Os slots são embaralhados aleatoriamente. Para reconstruir o segredo, todas as imagens são combinadas por XOR e deriva-se a chave da combinação fornecida.

Matematicamente, cada share aleatório $r_i$ é gerado para $i = 1,\dots,n-1$, e a última share é:

$$S_n = S \oplus r_1 \oplus r_2 \oplus \cdots \oplus r_{n-1}$$

Assim:

$$S_1 \oplus S_2 \oplus \cdots \oplus S_n = S$$

quando todas as $n$ imagens estão presentes. A ausência ou alteração de uma share impede a reconstrução correta por XOR e AES-GCM autentica o resultado.

### Formato v3

Cada payload persistido contém:

```text
salt(16)
70 slots × (ciphertext AES-GCM da chave de dados, 48 bytes)
nonce da seed(12)
seed cifrada e autenticação(162 bytes de base + 16 bytes de tag)
```

Na prática, o tamanho total é:

$$16 + 70 \times 48 + 12 + 162 + 16 = 3566\text{ bytes}$$

Os parâmetros criptográficos e a estrutura fazem parte do formato atual. Alterá-los pode tornar cofres antigos ilegíveis.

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

Cada signatário deve ter uma password distinta.

### `imagem demasiado pequena`

Use uma imagem maior com pelo menos 28.528 canais RGB; por exemplo, `95 x 101` ou maior.

### `formato não suportado; use PNG RGB/RGBA de 8 bits`

Use somente PNG RGB ou RGBA de 8 bits. A implementação atual não decodifica JPG, JPEG, WebP ou SVG.
