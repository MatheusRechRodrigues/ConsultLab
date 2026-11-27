# Estudo: AWS S3 Glacier, modelos de backup e retenção, e como evitar a "bola de neve" de backups

*Consult P&D · Pesquisa · 25/11/2026*
*Preços: lista oficial de preços da AWS para S3, região US East (N. Virginia), publicada em 21/11/2026. Outras regiões (ex.: São Paulo, sa-east-1) são mais caras; use a [calculadora da AWS](https://calculator.aws/) antes de orçar.*

---

## 1. Resumo executivo

- **S3 Glacier não é um serviço separado**: são três *classes de armazenamento* dentro do S3. Você coloca os objetos nelas por upload direto ou, mais comum, por **regras de ciclo de vida (lifecycle)**.
- As três variantes trocam **preço de armazenamento** por **tempo e custo de recuperação**:
  - **Instant Retrieval**: milissegundos, US$ 0,004/GB-mês.
  - **Flexible Retrieval**: minutos a 12 horas, US$ 0,0036/GB-mês.
  - **Deep Archive**: 12 a 48 horas, cerca de US$ 0,00099/GB-mês (cerca de 23 vezes mais barato que o S3 Standard).
- Toda classe Glacier tem **duração mínima de cobrança** (90 ou 180 dias). Apagar antes disso **não economiza**, porque você paga o restante do período.
- A "bola de neve" acontece quando **nada expira**: cópias diárias se acumulam, versões antigas ficam escondidas no versionamento, uploads incompletos ficam esquecidos e travas de imutabilidade (Object Lock / Vault Lock) congelam tudo. **Armazenamento barato não resolve isso, só adia a conta.**
- A receita que funciona é: **política de retenção definida no papel (ex.: GFS) → implementada em lifecycle / AWS Backup com expiração obrigatória → monitorada por Storage Lens, Budgets e Cost Explorer.**

---

## 2. As variantes do S3 Glacier

### 2.1 Comparativo

| | **Glacier Instant Retrieval** | **Glacier Flexible Retrieval** | **Glacier Deep Archive** |
|---|---|---|---|
| Armazenamento (US$/GB-mês) | 0,004 | 0,0036 | ~0,00099 |
| Acesso típico recomendado | 1 vez por trimestre | 1 a 2 vezes por ano | menos de 1 vez por ano |
| Tempo de recuperação | milissegundos (igual ao Standard-IA) | Expedited 1 a 5 min · Standard 3 a 5 h · Bulk 5 a 12 h | Standard até 12 h · Bulk até 48 h |
| Precisa "restaurar" antes de ler? | Não | Sim (gera cópia temporária) | Sim (gera cópia temporária) |
| Duração mínima cobrada | 90 dias | 90 dias | 180 dias |
| Tamanho mínimo cobrado | 128 KB por objeto | sem mínimo, mas +40 KB de overhead por objeto | sem mínimo, mas +40 KB de overhead por objeto |
| Custo de recuperação (US$/GB) | 0,03 | Expedited 0,03 (+ US$ 0,01 por requisição) · Standard 0,01 · **Bulk grátis** | Standard 0,02 · Bulk 0,0025 |
| Transição via lifecycle (por 1.000 objetos) | US$ 0,02 | US$ 0,03 | US$ 0,05 |

Para comparar: **S3 Standard** custa US$ 0,023/GB-mês e **Standard-IA** US$ 0,0125/GB-mês (mínimo de 30 dias).

Durabilidade: as três classes têm a mesma durabilidade do S3 Standard (projetada para 99,999999999%, os "11 noves").

### 2.2 Quando usar cada uma

- **Instant Retrieval**: backups que você precisa ler *na hora*, mas raramente. Exemplos: restaurações pontuais de arquivos de usuários, imagens médicas, cópias mensais que a equipe consulta de vez em quando. É mais barato que o Standard-IA para guardar, porém mais caro para ler.
- **Flexible Retrieval**: o clássico "backup e recuperação de desastre". Você aceita esperar horas. O **Bulk grátis** torna recuperações grandes e planejadas muito baratas.
- **Deep Archive**: retenção de longo prazo e conformidade (fiscal, jurídica, auditoria), como cópias anuais guardadas por 5 a 10 anos. É o armazenamento mais barato da AWS, mas é **de mão única**: o lifecycle não tira nada de lá; é preciso restaurar e copiar.

### 2.3 Pegadinhas de custo

1. **Exclusão antecipada**: apagar, sobrescrever ou mudar de classe antes de 90/180 dias cobra o restante do período. Exemplo: um backup diário enviado ao Deep Archive e apagado com 30 dias paga 180 dias mesmo assim. **Backups de vida curta não devem ir para o Glacier.**
2. **Overhead por objeto (Flexible e Deep Archive)**: cada objeto arquivado cobra **8 KB no preço do Standard + 32 KB no preço do Glacier**. Com milhões de arquivos pequenos, o overhead pode custar mais que os dados. **Agrupe em arquivos grandes (tar/zip) antes de arquivar.**
3. **Mínimo de 128 KB no Instant Retrieval**: um objeto de 10 KB é cobrado como 128 KB.
4. **Custo de transição**: cada objeto transicionado é uma requisição paga. Desde setembro de 2024, por padrão, **objetos com menos de 128 KB não são transicionados** pelo lifecycle, justamente para evitar isso.
5. **Restauração cobra duas vezes**: a cópia temporária restaurada é cobrada no preço do S3 Standard enquanto existir, além do arquivo original no Glacier.
6. **A cobrança começa quando a regra é satisfeita**, não quando a transição física termina. O relógio da duração mínima também começa ali.
7. **Uma regra não "pula" a duração mínima**: se a regra manda para o Instant Retrieval no dia 4 e para o Deep Archive no dia 20, o Deep Archive só acontece a partir do dia 94.

---

## 3. Modelos de backup e retenção

### 3.1 Tipos de backup

| Tipo | O que copia | Prós | Contras |
|---|---|---|---|
| **Completo (full)** | tudo | restauração simples | ocupa mais espaço |
| **Incremental** | o que mudou desde o último backup de qualquer tipo | rápido e pequeno | a restauração depende de toda a cadeia |
| **Diferencial** | o que mudou desde o último completo | restauração com 2 peças | cresce até o próximo completo |
| **Contínuo / PITR** | log de mudanças | volta a qualquer segundo | retenção curta (no AWS Backup, até 35 dias) |

Snapshots de EBS e RDS na AWS são **incrementais**: apagar um snapshot antigo nem sempre libera o espaço que você espera, porque blocos podem continuar referenciados por snapshots mais novos.

### 3.2 GFS (Grandfather-Father-Son, ou Avô-Pai-Filho)

O modelo mais usado para evitar o acúmulo. Mantém muitas cópias recentes e poucas antigas:

| Nível | Frequência | Quantas manter | Onde guardar (sugestão) |
|---|---|---|---|
| **Filho** | diário | 7 a 14 | S3 Standard / warm storage |
| **Pai** | semanal | 4 a 5 | Standard ou Standard-IA |
| **Avô** | mensal | 12 | Glacier Instant ou Flexible Retrieval |
| **Anual** (opcional) | anual | 5 a 10, conforme lei ou contrato | Glacier Deep Archive |

Com 7 + 4 + 12 + 7 = **30 cópias**, você tem histórico de 7 anos com um volume que **para de crescer** (só cresce o tamanho dos dados em si).

### 3.3 Outras referências

- **Regra 3-2-1**: 3 cópias, em 2 mídias diferentes, 1 fora do local. Na AWS: produção + cópia na mesma região + cópia em outra região ou conta (AWS Backup cross-region/cross-account copy).
- **3-2-1-1-0**: acrescenta 1 cópia imutável (Object Lock / Vault Lock) e 0 erros nos testes de restauração.
- **RPO/RTO definem a classe**: se o RTO é de minutos, Deep Archive não serve; se a cópia é só para auditoria, ele é a melhor opção.

---

## 4. A bola de neve de backups

### 4.1 Como ela se forma

1. **Backups sem data de expiração.** Cada job novo só soma.
2. **Versionamento sem limpeza de versões antigas.** No bucket versionado, sobrescrever ou "apagar" um arquivo **não apaga nada**: a versão antiga vira *noncurrent* e continua sendo cobrada, sem aparecer na listagem normal.
3. **Marcadores de exclusão (delete markers) órfãos** que poluem listagens e o lifecycle.
4. **Uploads multipart incompletos.** Partes de uploads que falharam ficam cobradas e não aparecem como objetos.
5. **Imutabilidade mal configurada.** Object Lock em modo Compliance ou AWS Backup Vault Lock com retenção longa (ou "Always") **não pode ser desfeito**, nem pela conta root.
6. **Mandar para o Glacier e esquecer**, achando que "é barato". É barato por GB, mas cresce sem limite.
7. **Cópias duplicadas**: a mesma coisa protegida por um script próprio, pelo AWS Backup e por replicação, cada um com sua retenção.

### 4.2 Simulação (100 GB por backup, 1 backup completo por dia)

| Cenário | Volume guardado | Custo mensal em S3 Standard | Custo mensal em Deep Archive |
|---|---|---|---|
| Sem expiração, após 1 ano | 36,5 TB | ~US$ 840 | ~US$ 36 |
| Sem expiração, após 3 anos | 109,5 TB | ~US$ 2.518 | ~US$ 108 |
| Sem expiração, após 5 anos | 182,5 TB | ~US$ 4.198 | ~US$ 181 |
| **GFS (7 diários + 4 semanais + 12 mensais + 7 anuais)** | **3 TB, estável** | **~US$ 30 no total** (diários e semanais em Standard, mensais no Flexible, anuais no Deep Archive) | |

Sem expiração em Standard, o gasto **acumulado** em 5 anos passa de **US$ 126 mil**. Com GFS, fica perto de US$ 1.800. Na prática, backups incrementais reduzem os números absolutos, mas **a curva de crescimento é a mesma**. Cálculo simplificado: preços de us-east-1, sem requisições nem transferência.

---

## 5. Como evitar a bola de neve (checklist prático)

### 5.1 Política antes da tecnologia
- Escreva a **política de retenção** por tipo de dado: quanto tempo, quantas cópias, qual RPO/RTO e qual base legal (ex.: obrigações fiscais, LGPD). A LGPD também pede **não guardar dados pessoais além do necessário**, então reter "para sempre" é, além de caro, um risco.
- **Todo backup nasce com data de morte.** Nenhum job ou regra sem `Expiration` / `DeleteAfterDays`.

### 5.2 S3 Lifecycle (para backups guardados em buckets)

Regras essenciais em **todo** bucket de backup:

| Ação | Para quê |
|---|---|
| `Transition` | descer de classe conforme a idade (Standard → Glacier) |
| `Expiration` | expirar a versão atual após X dias |
| `NoncurrentVersionTransition` | mandar versões antigas para uma classe mais barata |
| **`NoncurrentVersionExpiration`** + `NewerNoncurrentVersions` | **apagar de fato** as versões antigas; pode manter as N mais recentes (1 a 100) |
| **`ExpiredObjectDeleteMarker`** | limpar delete markers órfãos |
| **`AbortIncompleteMultipartUpload`** | descartar uploads incompletos após N dias |

Exemplo de configuração (JSON para `aws s3api put-bucket-lifecycle-configuration`), alinhado ao GFS por prefixo:

```json
{
  "Rules": [
    {
      "ID": "diarios-14d",
      "Filter": { "Prefix": "daily/" },
      "Status": "Enabled",
      "Expiration": { "Days": 14 },
      "NoncurrentVersionExpiration": { "NoncurrentDays": 1 }
    },
    {
      "ID": "semanais-35d",
      "Filter": { "Prefix": "weekly/" },
      "Status": "Enabled",
      "Expiration": { "Days": 35 },
      "NoncurrentVersionExpiration": { "NoncurrentDays": 1 }
    },
    {
      "ID": "mensais-1ano-glacier",
      "Filter": { "Prefix": "monthly/" },
      "Status": "Enabled",
      "Transitions": [{ "Days": 1, "StorageClass": "GLACIER_IR" }],
      "Expiration": { "Days": 365 },
      "NoncurrentVersionExpiration": { "NoncurrentDays": 1 }
    },
    {
      "ID": "anuais-7anos-deep",
      "Filter": { "Prefix": "yearly/" },
      "Status": "Enabled",
      "Transitions": [{ "Days": 1, "StorageClass": "DEEP_ARCHIVE" }],
      "Expiration": { "Days": 2557 },
      "NoncurrentVersionExpiration": { "NoncurrentDays": 1 }
    },
    {
      "ID": "higiene-do-bucket",
      "Filter": {},
      "Status": "Enabled",
      "AbortIncompleteMultipartUpload": { "DaysAfterInitiation": 7 },
      "Expiration": { "ExpiredObjectDeleteMarker": true }
    }
  ]
}
```

Cuidados:
- Note que **diários e semanais ficam em Standard**: eles expiram antes dos 90 dias mínimos do Glacier, então mandá-los para lá sairia mais caro.
- Em bucket versionado, `Expiration` sozinho **só cria um delete marker**. Sem `NoncurrentVersionExpiration`, os dados continuam lá e continuam sendo cobrados. **Essa é a causa número 1 da bola de neve escondida.**
- Use filtro de tamanho (`ObjectSizeGreaterThan`) para não transicionar objetos pequenos.
- Limites: até 1.000 regras por bucket; ações que dependem de tag não aceitam `AbortIncompleteMultipartUpload` nem `ExpiredObjectDeleteMarker`.

### 5.3 AWS Backup (para EC2, EBS, RDS, DynamoDB, EFS, S3 etc.)

- Centralize em **backup plans** com regras que definam frequência e **lifecycle obrigatório** (`DeleteAfterDays`; opcionalmente `MoveToColdStorageAfterDays`).
- Monte o GFS como **várias regras no mesmo plano**: diária (retém 14 d), semanal (35 d), mensal (12 meses, com cold storage), anual (7 anos, com cold storage).
- **Cold storage**: exige retenção total de pelo menos **90 dias**. A AWS recomenda não mover para cold antes de **8 dias** (senão ela cria outro backup completo "warm"). Só alguns recursos suportam cold storage (consulte a tabela de [feature availability by resource](https://docs.aws.amazon.com/aws-backup/latest/devguide/backup-feature-availability.html#features-by-resource)).
- **Backups contínuos (PITR)** ficam no máximo **35 dias**: use para RPO curto, não para histórico.
- Atenção às **cópias entre regiões ou contas**: cada cópia tem a própria retenção. Configure o lifecycle da cópia também.
- Use **AWS Backup Audit Manager** para alertar sobre recursos sem plano ou planos sem retenção mínima/máxima.

### 5.4 Imutabilidade (Object Lock e Vault Lock): proteja, mas com limite

| | Governance | Compliance |
|---|---|---|
| Quem pode remover/encurtar | quem tiver `s3:BypassGovernanceRetention` (S3) ou permissão IAM (Backup) | **ninguém**, nem a conta root nem a AWS |
| Para que serve | proteção contra erro e ransomware, com uma "saída de emergência" | exigência regulatória (SEC 17a-4, FINRA etc.) |

Regras de ouro:
- **Comece em Governance.** Use Compliance só com exigência legal clara.
- No **Vault Lock em modo Compliance** existe um **período de carência mínimo de 3 dias (72 h)** para testar e desfazer. Depois disso, a trava é permanente.
- Defina **`MaxRetentionDays`** no Vault Lock: isso **impede** que alguém crie backups com retenção exagerada ou "Always" (que seriam eternos e impossíveis de apagar).
- No S3 Object Lock em Compliance, **a única forma de apagar antes do prazo é encerrar a conta AWS**. Um erro de digitação (ex.: 3650 dias em vez de 365) vira 10 anos de cobrança.
- Legal hold não tem prazo: precisa de um processo para revisar e remover.
- Object Lock exige versionamento, então as regras de versões antigas da seção 5.2 se tornam ainda mais importantes.

### 5.5 Monitoramento: não deixe o problema ficar invisível

- **S3 Storage Lens**: painel de volume por bucket e por classe, bytes em versões *noncurrent*, delete markers e uploads multipart incompletos. **É o melhor detector de bola de neve.**
- **S3 Inventory**: lista diária ou semanal de objetos e versões, com classe, tamanho e status de lock, para auditoria.
- **AWS Budgets**: orçamento mensal com alerta (ex.: 80% e 100%) filtrado por serviço S3 / AWS Backup ou por tag `backup`.
- **Cost Explorer / Cost Anomaly Detection**: tendência por *usage type* (ex.: `TimedStorage-GDA-ByteHrs`, `EarlyDelete-*`). Picos de `EarlyDelete` indicam backups de vida curta indo para o Glacier.
- **Tags obrigatórias** (`backup-policy`, `owner`, `retention`) para saber de quem é cada custo.
- **Revisão trimestral**: comparar o volume real com o volume esperado pela política (no GFS, ~30 cópias). Se o volume real cresce todo mês, algo está sem expiração.
- **Teste de restauração** periódico (AWS Backup Restore Testing): backup que nunca foi testado não conta.

---

## 6. Recomendação de arquitetura para começar

1. Defina a política GFS por tipo de dado e documente a base legal de cada retenção.
2. Use o **AWS Backup** para recursos (EC2/EBS/RDS/EFS/DynamoDB) com um plano GFS e `DeleteAfterDays` em todas as regras.
3. Para arquivos e dumps em S3: um bucket de backup **versionado**, com o lifecycle da seção 5.2 (incluindo **as regras de higiene**).
4. Classes: diários e semanais em **Standard**; mensais em **Glacier Instant Retrieval** (ou Flexible, se o RTO aceitar horas); anuais em **Deep Archive**.
5. Imutabilidade: **Vault Lock em Governance** com `MaxRetentionDays`, e cópia em outra conta/região.
6. Ative **Storage Lens + Budgets + Cost Anomaly Detection** no primeiro dia.

---

## 7. Próximos passos sugeridos para o estudo

- Refazer a tabela de preços para **sa-east-1 (São Paulo)** e comparar com armazenar em us-east-1 (avaliando latência, LGPD e transferência).
- Estudar o **S3 Intelligent-Tiering** com Archive Access / Deep Archive Access, uma alternativa automática sem custo de recuperação.
- Montar um laboratório: bucket de teste com o lifecycle acima e acompanhar no Storage Lens.

---

## Fontes oficiais

- Lista de preços oficial do S3 (Price List API, us-east-1, publicada em 21/11/2026): `pricing.us-east-1.amazonaws.com/offers/v1.0/aws/AmazonS3/current/us-east-1/index.json`
- Página de preços do S3: https://aws.amazon.com/s3/pricing/
- Classes Glacier no S3: https://docs.aws.amazon.com/AmazonS3/latest/userguide/glacier-storage-classes.html
- Considerações sobre transições de lifecycle: https://docs.aws.amazon.com/AmazonS3/latest/userguide/lifecycle-transition-general-considerations.html
- Elementos das regras de lifecycle: https://docs.aws.amazon.com/AmazonS3/latest/userguide/intro-lifecycle-rules.html
- S3 Object Lock: https://docs.aws.amazon.com/AmazonS3/latest/userguide/object-lock.html
- AWS Backup, criar plano de backup: https://docs.aws.amazon.com/aws-backup/latest/devguide/creating-a-backup-plan.html
- AWS Backup Vault Lock: https://docs.aws.amazon.com/aws-backup/latest/devguide/vault-lock.html

*Observação: o preço de armazenamento do Deep Archive (~US$ 0,00099/GB-mês) é o valor público conhecido e coincide com o tier "Deep Archive Access" do Intelligent-Tiering na mesma lista. Os custos por requisição de restauração do Deep Archive não estavam na extração e devem ser conferidos na página de preços.*
