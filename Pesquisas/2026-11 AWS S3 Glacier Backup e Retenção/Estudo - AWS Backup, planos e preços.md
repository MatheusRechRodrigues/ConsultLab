# Estudo: AWS Backup, planos de backup e preços

*Consult P&D · Pesquisa · 26/11/2026 · terceiro arquivo da linha "AWS S3 Glacier, backup e retenção"*

*Preços: lista oficial de preços da AWS (Price List API) para AWS Backup, Amazon RDS e Amazon S3 na região US East (N. Virginia), conferida em 25 e 26/11/2026. A região de São Paulo é mais cara: use a [calculadora da AWS](https://calculator.aws/) antes de orçar.*

---

## 1. Resumo

- O **AWS Backup** é o "painel central" de backup da AWS. Você cria um **plano de backup** (quando fazer, quanto tempo guardar, para onde copiar) e **atribui recursos** a ele (EC2, EBS, RDS, Aurora, EFS, DynamoDB, S3, FSx, VMware etc.).
- Ele **não usa as classes do S3 Glacier** que estudamos. Tem os próprios tiers: **warm** (padrão) e **cold** (frio, mais barato, mínimo de 90 dias). Para o EBS, o cold é o **EBS Snapshots Archive**.
- **Backup não é armazenamento barato.** O backup "warm" de EFS e S3 custa **US$ 0,05/GB-mês**, mais que o dobro do S3 Standard (0,023) e cerca de 50 vezes o Glacier Deep Archive (~0,00099). O valor está na automação, na restauração pontual e na proteção, não no preço por GB.
- O que define a conta é a **regra de ciclo de vida do plano** ("Período de retenção total" / `DeleteAfterDays`). **Se o campo ficar vazio, o backup é guardado para sempre**, e essa é a principal fonte de bola de neve no AWS Backup.

---

## 2. A tela "AWS Backup > Planos de backup > Criar plano de backup"

Os nomes abaixo seguem a documentação. No console em português, os rótulos podem variar um pouco.

### 2.1 Opções de início

1. **Começar com um modelo**: planos prontos da AWS. A ideia é escolher um e ajustar a retenção.
2. **Criar um novo plano**: configurar tudo do zero (o fluxo descrito abaixo).
3. **Definir um plano usando JSON / CLI**: colar ou enviar o JSON do plano. É o melhor caminho para padronizar e versionar.

### 2.2 Campos do plano e das regras

| Campo | O que é | Padrão / limite | Impacto no custo |
|---|---|---|---|
| **Nome do plano** | identificador | até 50 caracteres, único | nenhum |
| **Tags do plano** | organização | opcional | ajudam a rastrear custo |
| **Nome da regra** | um plano pode ter várias regras (ex.: diária, mensal, anual) | | Cada regra gera cópias próprias: **regras sobrepostas duplicam custo** |
| **Cofre de backup (vault)** | onde os pontos de recuperação ficam (chave KMS e controle de acesso) | "Default" ou um novo | Cofre com **Vault Lock** impede apagar (ver seção 5) |
| **Frequência** | a cada hora, 12 h, diária, semanal, mensal ou cron | mínimo: a cada hora | Mais frequência significa mais pontos de recuperação para guardar |
| **Janela de backup** | início e prazo para concluir | início 00:30 local; "iniciar em" 8 h; "concluir em" 7 dias | nenhum direto |
| **Backups contínuos / PITR** | restaurar a qualquer segundo | retenção de **1 a 35 dias** | Bom para RPO curto; **não serve como histórico** |
| **Ciclo de vida: mover para cold storage** | muda para o tier frio após X dias | mínimo recomendado de **8 dias** em warm; **pelo menos 90 dias** em cold | Barateia (EFS: 0,05 → 0,01), mas apagar antes de 90 dias em cold **cobra o restante** |
| **Ciclo de vida: período de retenção total** | quando o backup é apagado | de 1 dia a 100 anos, **ou para sempre se vazio** | **É o campo que evita a bola de neve** |
| **Indexação** | cria um índice para buscar arquivos dentro do backup | opcional (EBS e S3) | US$ 0,02 por milhão de itens por mês, mais o custo de criar o índice |
| **Verificação de malware** | GuardDuty analisa o backup (EC2, EBS, S3) | opcional; varredura completa ou incremental | Cobrado no GuardDuty, por GB analisado |
| **Copiar para destino** | cópia em outra região ou conta | opcional; **tem a própria retenção** | Transferência (US$ 0,02 a 0,04/GB) **e armazenamento em dobro** |
| **Tags nos pontos de recuperação** | etiquetas em cada backup | opcional | Permitem ver o custo por tag no Cost Explorer |
| **Configurações avançadas** | Windows VSS (EC2) e exclusão de ACLs/tags (S3) | opcional | nenhum direto |

### 2.3 Depois de salvar: atribuir recursos

- Ative os serviços em **Configurações > Opt-in de serviço**, senão os recursos não entram no backup.
- Escolha a **função IAM** (o console pode criar a `AWSBackupDefaultServiceRole`).
- Selecione os recursos de uma destas formas:
  - **Todos os recursos**: perigoso, pode trazer muita coisa sem querer.
  - **Tipos específicos de recurso**.
  - **Por tags**, por exemplo `backup = diario`. **É a forma recomendada.**
- É possível refinar a seleção com condições e exclusões. Limites por atribuição: 500 ARNs, 30 ARNs com curinga, 30 condições e 30 tags.

---

## 3. Como o AWS Backup cobra

Componentes da conta:
1. **Armazenamento** dos pontos de recuperação, em GB-mês (warm ou cold).
2. **Restauração**, por GB restaurado (para alguns recursos).
3. **Transferência entre regiões** para as cópias.
4. **Recursos extras**: teste de restauração, Audit Manager, indexação e busca, malware.
5. **Exclusão antecipada** do cold storage (antes de 90 dias).

Não há taxa mínima nem taxa de configuração.

### 3.1 Armazenamento por tipo de recurso (US$/GB-mês, us-east-1)

| Recurso | Warm | Cold | Quem cobra |
|---|---|---|---|
| **EFS** | 0,05 | 0,01 | AWS Backup |
| **S3** | 0,05 (tier warm de baixo custo: 0,035 após 60 dias mínimos) | não tem | AWS Backup (+ requisições GET/LIST no S3) |
| **EBS** | 0,05 (snapshot padrão) | 0,0125 (Snapshots Archive) | Amazon EBS |
| **RDS** (MySQL, PostgreSQL, SQL Server etc.) | 0,095, acima da cota grátis (= tamanho do banco) | não tem | Amazon RDS |
| **Aurora** | 0,021, acima da cota grátis | não tem | Amazon RDS |
| **DynamoDB** | 0,10 | 0,03 | AWS Backup |
| **VMware** | 0,05 | 0,01 | AWS Backup |
| **SAP HANA em EC2** | 0,06 | 0,01 | AWS Backup |
| **EKS** | 0,01 + US$ 0,10 por namespace no backup | não tem | AWS Backup |

Para comparar com o estudo anterior: S3 Standard custa 0,023, Glacier Instant Retrieval 0,004, Flexible Retrieval 0,0036 e Deep Archive ~0,00099.

### 3.2 Restauração e transferência

| Item | Preço |
|---|---|
| Restaurar do warm (EFS, S3, VMware, SAP HANA) | US$ 0,02/GB |
| Restaurar do cold (EFS, VMware, SAP HANA) | US$ 0,03/GB |
| Restaurar DynamoDB | US$ 0,15/GB (warm) · US$ 0,20/GB (cold) |
| Restaurar parcial (EFS) | + US$ 0,50 por job |
| Cópia entre regiões | US$ 0,02/GB (S3) · US$ 0,04/GB (EFS, DynamoDB, VMware) |

### 3.3 Extras

| Item | Preço |
|---|---|
| **Teste de restauração** | US$ 1,50 por ponto de recuperação restaurado + custo da restauração |
| **Audit Manager** | US$ 0,00125 por avaliação (US$ 1,25 por 1.000) + itens de configuração no AWS Config |
| **Índice de backup** (EBS/S3) | US$ 0,02 por milhão de itens por mês |
| **Cofre logicamente isolado (air-gapped)** | armazenamento um pouco mais caro (ex.: EFS cold 0,0115; EBS cold 0,0144) |

### 3.4 Pegadinhas de cobrança

1. **RDS e Aurora cobram no RDS, não no AWS Backup.** Quem olha só a linha "Backup" da fatura não vê esse custo.
2. **Snapshots "manuais" de Aurora feitos pelo AWS Backup são completos** e cobrados pelo tamanho cheio depois do período de retenção automática.
3. **Retenção menor que o intervalo** entre backups pode tornar *cada* backup um backup completo. A AWS recomenda pelo menos uma semana em warm.
4. **Mover para cold cedo demais** (menos de 8 dias) faz o AWS Backup criar outro backup completo em warm.
5. **EBS no cold vira snapshot completo**: arquivar um volume de 500 GB que só mudou 5 GB passa a cobrar 500 GB.
6. **Backup de S3 pelo AWS Backup**: objetos menores que 128 KB são cobrados como 128 KB, e há GETs e LISTs no bucket a cada backup.
7. **Apagar o plano não apaga os backups.** Os pontos de recuperação ficam no cofre até vencer a retenção, e se ela era "para sempre", ficam para sempre.
8. **Apagar o recurso de origem também não apaga os backups**: o EC2 foi desligado, mas os snapshots continuam sendo cobrados.

---

## 4. AWS Backup e S3 Glacier: quando usar cada um

| Pergunta | AWS Backup | S3 + lifecycle para Glacier |
|---|---|---|
| O que protege | recursos inteiros (máquinas, discos, bancos, sistemas de arquivos, buckets) | arquivos e objetos que você mesmo grava (dumps, exports, tar) |
| Restauração | com poucos cliques, inclusive a um ponto no tempo (PITR) | restaurar o objeto (horas no Flexible e no Deep Archive) e reimportar |
| Preço por GB | 0,01 a 0,10 | 0,00099 a 0,004 |
| Retenção | regras do plano (warm, cold, retenção total) | regras de lifecycle do bucket |
| Imutabilidade | Vault Lock | S3 Object Lock |
| Melhor para | RPO/RTO curtos, recuperação operacional e de desastre | **arquivo de longo prazo e conformidade (anos)** |

**Modelo híbrido recomendado:**
- **AWS Backup** para os backups operacionais: diários e semanais, e talvez mensais em cold, com **retenção curta** (dias a meses).
- **Exportar para S3 + Deep Archive** para os backups anuais e de conformidade, como dumps de banco ou o **export de snapshots do RDS para S3**, a US$ 0,010/GB exportado. Guardar 7 anos a ~0,00099/GB-mês sai **10 a 100 vezes mais barato** que manter esses pontos no AWS Backup.

Exemplo: banco RDS de 200 GB com 7 cópias anuais.
- Snapshots completos no RDS: 1.400 GB × 0,095 = **~US$ 133/mês**.
- Exportados para S3 Deep Archive: 1.400 GB × 0,00099 = **~US$ 1,40/mês**, mais US$ 2 por export. O export em Parquet costuma ser menor que o banco.
- **Atenção à troca**: o export do RDS para S3 vira arquivos Parquet, não um snapshot restaurável com um clique. A restauração vira um processo de importar os dados de volta.

---

## 5. Bola de neve no AWS Backup: causas e controles

| Causa | Controle |
|---|---|
| Retenção total vazia (padrão "para sempre") | **Preencher sempre** o período de retenção total; no Vault Lock, definir `MaxRetentionDays` para que jobs sem limite falhem |
| Regra diária com retenção longa (ex.: 365 dias de diários) | Usar **GFS**: diários com 7 a 35 dias, semanais com ~5 semanas, mensais com 12 meses em cold, anuais com N anos (ou exportados para Deep Archive) |
| Recurso em vários planos (tags repetidas, "todos os recursos") | Uma única tag de política por recurso (`backup-policy = gfs-padrao`); revisar as atribuições |
| Cópia entre regiões sem retenção | Configurar o ciclo de vida da **cópia** também, de preferência mais curto que o da origem |
| Vault Lock Compliance com retenção exagerada | Começar em **Governance**; usar Compliance só com exigência legal; aproveitar a carência de 3 dias para testar |
| Pontos de recuperação órfãos (plano ou recurso apagado) | Revisão mensal no cofre: filtrar pontos sem plano ativo ou de recursos que não existem mais |
| Snapshots manuais fora do AWS Backup | Proibir por política (SCP) ou trazer tudo para o AWS Backup |
| Cold storage com exclusão antecipada | Só mandar para cold o que vai ficar mais de 90 dias lá |

### 5.1 Plano GFS de referência (JSON para "Definir usando JSON" ou CLI)

```json
{
  "BackupPlan": {
    "BackupPlanName": "gfs-padrao",
    "Rules": [
      {
        "RuleName": "diario-14d",
        "TargetBackupVaultName": "cofre-producao",
        "ScheduleExpression": "cron(0 3 ? * * *)",
        "ScheduleExpressionTimezone": "America/Sao_Paulo",
        "StartWindowMinutes": 480,
        "CompletionWindowMinutes": 1440,
        "Lifecycle": { "DeleteAfterDays": 14 }
      },
      {
        "RuleName": "semanal-35d",
        "TargetBackupVaultName": "cofre-producao",
        "ScheduleExpression": "cron(0 4 ? * 1 *)",
        "ScheduleExpressionTimezone": "America/Sao_Paulo",
        "Lifecycle": { "DeleteAfterDays": 35 }
      },
      {
        "RuleName": "mensal-12m-cold",
        "TargetBackupVaultName": "cofre-producao",
        "ScheduleExpression": "cron(0 5 1 * ? *)",
        "ScheduleExpressionTimezone": "America/Sao_Paulo",
        "Lifecycle": { "MoveToColdStorageAfterDays": 30, "DeleteAfterDays": 365 },
        "CopyActions": [
          {
            "DestinationBackupVaultArn": "arn:aws:backup:us-east-1:CONTA-DR:backup-vault:cofre-dr",
            "Lifecycle": { "DeleteAfterDays": 90 }
          }
        ]
      }
    ]
  }
}
```

- A regra mensal respeita `DeleteAfterDays >= MoveToColdStorageAfterDays + 90` (365 ≥ 120).
- **As cópias anuais ficam de fora de propósito**: elas vão para o S3 Deep Archive (seção 4).
- Atribuição de recursos: tag `backup-policy = gfs-padrao`.

### 5.2 Simulação simplificada (EFS de 1 TB, cerca de 1% de mudança por dia)

| Cenário | Volume aproximado | Custo mensal aproximado |
|---|---|---|
| Diário **sem retenção**, após 1 ano | 1 TB + 364 × 10 GB ≈ 4,6 TB warm | **~US$ 232**, e sobe ~US$ 15 a cada mês |
| Diário **sem retenção**, após 3 anos | ≈ 11,9 TB warm | **~US$ 597** |
| **GFS acima** (14 diários + 5 semanais warm, 12 mensais cold) | ~1,5 TB warm + ~4 TB cold | **~US$ 115, estável** |

Hipóteses: backups incrementais, preços de us-east-1, sem cópia entre regiões nem restaurações. Os números servem para mostrar a **forma da curva**, não para orçamento.

### 5.3 Monitoramento específico

- **Audit Manager** com controles como "plano com retenção mínima/máxima", "recurso protegido por plano" e "cópia entre regiões". Custa US$ 1,25 por 1.000 avaliações.
- **Cost Explorer** filtrando o serviço *AWS Backup* **e também** *EC2-Other* (snapshots EBS) e *RDS* (armazenamento de backup), já que parte da conta cai fora da linha "Backup".
- **Tags de alocação de custo** nos pontos de recuperação, ativadas no Billing.
- **AWS Budgets** com alerta mensal para Backup + snapshots.
- **Teste de restauração** mensal de amostras (US$ 1,50 por ponto), para garantir que o que está sendo pago funciona.

---

## 6. Próximos passos sugeridos

- Abrir no console (região sa-east-1) um plano de teste com a tag `backup-policy = gfs-padrao` em um recurso pequeno e acompanhar a fatura por um mês.
- Levantar os preços do AWS Backup em **sa-east-1** para refazer as tabelas.
- Testar o **export de snapshot RDS para S3 + Deep Archive** como caminho das cópias anuais.

---

## Fontes oficiais

- Criar plano de backup: https://docs.aws.amazon.com/aws-backup/latest/devguide/creating-a-backup-plan.html
- Opções e configuração do plano: https://docs.aws.amazon.com/aws-backup/latest/devguide/plan-options-and-configuration.html
- Atribuir recursos: https://docs.aws.amazon.com/aws-backup/latest/devguide/assigning-resources.html
- Medição, custos e cobrança: https://docs.aws.amazon.com/aws-backup/latest/devguide/metering-and-billing.html
- Página de preços do AWS Backup: https://aws.amazon.com/backup/pricing/
- Vault Lock: https://docs.aws.amazon.com/aws-backup/latest/devguide/vault-lock.html
- Preços do EBS Snapshots Archive: https://docs.aws.amazon.com/ebs/latest/userguide/snapshot-archive-pricing.html
- AWS Price List API (AWSBackup, AmazonRDS, AmazonS3, us-east-1).
