# Comparativo: modelos parecidos com o S3 Glacier

*Consult P&D · Pesquisa · 25/11/2026 · complemento de "Estudo - S3 Glacier, backup e retenção.md"*

Preços por GB-mês em dólar, nas regiões dos EUA, para comparar ordens de grandeza. A região de São Paulo costuma ser mais cara em todos os provedores.

Legenda de confiabilidade:
- ✅ valor conferido na lista oficial de preços ou na documentação do provedor (nov/2026).
- ⚠️ valor de referência que não consegui confirmar em fonte oficial nesta pesquisa. Confira antes de orçar.

---

## 1. Visão geral (tabela única)

| Provedor / classe | Armazenamento (US$/GB-mês) | Prazo mínimo cobrado | Tempo para ler | Custo para ler (US$/GB) | Risco de bola de neve |
|---|---|---|---|---|---|
| **AWS S3 Standard** | 0,023 ✅ | nenhum | imediato | 0 | Alto em volume (é o mais caro) |
| **AWS S3 Standard-IA** | 0,0125 ✅ | 30 dias ✅ | imediato | 0,01 ✅ | Médio |
| **AWS S3 One Zone-IA** | 0,01 ✅ | 30 dias ✅ | imediato | 0,01 ✅ | Médio (só 1 zona: não serve como cópia única) |
| **AWS S3 Intelligent-Tiering** | 0,023 → 0,0125 → 0,004 automático; opcional 0,0036 / 0,00099 ✅ | nenhum ✅ (objetos <128 KB ficam fora da automação) | imediato; camadas Archive opcionais levam horas | 0 ✅ | Baixo no custo, alto no volume: **ele barateia, mas não apaga nada** |
| **AWS S3 Glacier Instant Retrieval** | 0,004 ✅ | 90 dias ✅ | milissegundos | 0,03 ✅ | Médio |
| **AWS S3 Glacier Flexible Retrieval** | 0,0036 ✅ | 90 dias ✅ | 1 min a 12 h | 0 a 0,03 ✅ | Médio |
| **AWS S3 Glacier Deep Archive** | ~0,00099 ✅ | 180 dias ✅ | 12 a 48 h | 0,0025 a 0,02 ✅ | **Alto**: é tão barato que ninguém percebe crescer |
| **AWS EBS Snapshots Archive** | 0,0125 ✅ (snapshot normal: 0,05) | 90 dias ✅ | horas (restauração para o tier padrão) | 0,03 ✅ | **Alto**: o snapshot vira *completo* ao arquivar |
| **AWS Backup, cold storage** (EFS / VMware) | 0,01 ✅ (warm: 0,05) | 90 dias de retenção total ✅ | horas | 0,03 ✅ | Médio, controlado pelo `DeleteAfterDays` do plano |
| **AWS Backup, cold storage** (DynamoDB) | 0,03 ✅ (warm: 0,10) | 90 dias ✅ | horas | 0,20 ✅ | Médio |
| **Azure Blob Cool** | ~0,01 ⚠️ | 30 dias ✅ | imediato | ~0,01 ⚠️ | Médio |
| **Azure Blob Cold** | ~0,0036 a 0,0045 ⚠️ | 90 dias ✅ | imediato | ~0,03 ⚠️ | Médio |
| **Azure Blob Archive** | ~0,001 a 0,002 ⚠️ | 180 dias ✅ | até 15 h ✅ (prioridade alta: menos de 1 h) | ~0,02 normal / ~0,10 prioridade alta ⚠️ | Alto (equivalente ao Deep Archive) |
| **Google Cloud Nearline** | 0,010 ✅ | 30 dias ✅ | imediato | 0,01 ✅ | Médio |
| **Google Cloud Coldline** | 0,004 ✅ | 90 dias ✅ | imediato | 0,02 ✅ | Médio |
| **Google Cloud Archive** | 0,0012 ✅ | **365 dias** ✅ | **imediato** (milissegundos) | 0,05 ✅ | Alto, e o prazo mínimo é o mais longo |
| **Backblaze B2** | 0,00695 (US$ 6,95/TB) ✅ | **nenhum** ✅ | imediato | 0 até 3x o volume guardado por mês, depois 0,01 ✅ | Baixo na taxa, mas **sem tiers**: tudo custa igual para sempre |
| **Wasabi (pague pelo uso)** | 0,00799 (US$ 7,99/TB) ✅ | 90 dias ✅ + mínimo de 1 TB cobrado | imediato | 0 (sem taxa de saída nem de API) ✅ | Médio: o prazo de 90 dias vale para *tudo* |

Observações importantes:
- **Google Archive é o único "arquivo frio" com leitura imediata**: não há etapa de restauração, só a taxa por GB lido. Em troca, cobra 365 dias mínimos.
- **Azure tem um tier "Cold" (90 dias, leitura imediata)** que concorre diretamente com o Glacier Instant Retrieval e o GCS Coldline.
- **Backblaze e Wasabi não têm camadas**: o preço é único e baixo, sem taxa de recuperação. Funcionam bem para backups "quentes" de médio prazo, mas não chegam ao custo do Deep Archive para guardar anos.
- Os preços do Azure não foram confirmados porque a API oficial de preços estava inacessível daqui e a página oficial não mostrou os valores. Use a [calculadora do Azure](https://azure.microsoft.com/pricing/calculator/).

---

## 2. Detalhes por grupo

### 2.1 AWS: as classes vizinhas do Glacier

- **Standard-IA**: para backups recentes (as últimas semanas) que talvez precisem ser restaurados rápido. Cobra mínimo de 30 dias e de 128 KB por objeto.
- **One Zone-IA**: 20% mais barato que o Standard-IA, mas fica em **uma única zona de disponibilidade**. Só faz sentido para **cópias secundárias** que podem ser recriadas.
- **Intelligent-Tiering**: move cada objeto sozinho, conforme o acesso. Após 30 dias sem acesso vai para Infrequent; após 90, para Archive Instant. As camadas opcionais Archive Access (90+ dias) e Deep Archive Access (180+ dias) são ativadas por configuração. Não cobra recuperação nem prazo mínimo, mas cobra **US$ 0,0025 por 1.000 objetos por mês** de monitoramento. Bom para dados com acesso imprevisível. **Para backup, onde o padrão de acesso já é conhecido, lifecycle direto para o Glacier costuma ser mais barato.**
- **EBS Snapshots Archive**: 75% mais barato que o snapshot padrão, mas **o snapshot incremental vira completo** ao ser arquivado. Arquivar o snapshot de um volume de 500 GB que mudou só 5 GB passa a cobrar 500 GB. Use só para snapshots mensais ou anuais de longa retenção. Limite de 25 snapshots arquivados por volume.
- **AWS Backup cold storage**: o tier frio dentro do AWS Backup. Exige retenção total de pelo menos 90 dias. O preço depende do recurso: EFS/VMware a US$ 0,01 e DynamoDB a US$ 0,03, em vez de US$ 0,10 no warm.

### 2.2 Azure Blob Storage

- Quatro tiers online: Hot, Cool (30 dias), Cold (90 dias) e um offline, Archive (180 dias).
- O Archive exige **reidratação** (mudar de tier ou copiar o blob), que leva **até 15 horas** na prioridade padrão.
- O Azure tem **lifecycle management policies** parecidas com as do S3, incluindo ações para versões antigas e snapshots.
- Imutabilidade: **immutable storage** com políticas de retenção por tempo (que podem ser travadas) e legal hold. É o equivalente ao Object Lock.
- O **soft delete** e o versionamento, se ligados sem prazo, também geram bola de neve.

### 2.3 Google Cloud Storage

- Classes: Standard, Nearline (30 dias), Coldline (90 dias) e Archive (365 dias). **Todas com leitura em milissegundos e a mesma API.**
- **Autoclass**: equivalente ao Intelligent-Tiering, move objetos sozinho entre classes.
- **Object Lifecycle Management** com `Delete`, `SetStorageClass`, `numNewerVersions` e `daysSinceNoncurrentTime`, como no S3.
- Imutabilidade: **Bucket Lock** (política de retenção travada, irreversível) e **Object Retention Lock**.
- Ponto de atenção: um backup apagado antes de 365 dias no Archive paga o ano inteiro.

### 2.4 Backblaze B2 e Wasabi (armazenamento "S3-compatível" barato)

- Ambos falam a API do S3, então funcionam com as mesmas ferramentas (Veeam, rclone, restic etc.).
- **B2**: US$ 6,95/TB, sem prazo mínimo e com saída grátis até 3x o volume guardado. Tem Object Lock e regras de lifecycle (mais simples que as do S3).
- **Wasabi**: US$ 7,99/TB, sem cobrança de saída nem de API, mas com **prazo mínimo de 90 dias para qualquer objeto** e **1 TB mínimo cobrado**. Backups diários apagados em 7 dias pagam 90 dias, o que funciona como uma "bola de neve" de cobrança mesmo sem bola de neve de dados.
- Bons como **segunda cópia fora da AWS** (a regra 3-2-1 com outro provedor), não como arquivo de 7 anos.

---

## 3. Onde cada um faz mais sentido

| Necessidade | Melhor encaixe |
|---|---|
| Backups diários e semanais (vida curta, restauração rápida) | S3 Standard / Standard-IA, Backblaze B2, Azure Hot/Cool |
| Mensais que podem precisar de restauração imediata | Glacier Instant Retrieval, GCS Coldline, Azure Cold |
| Mensais em que esperar horas é aceitável | Glacier Flexible Retrieval (Bulk grátis) |
| Anuais / conformidade de 5 a 10 anos | Glacier Deep Archive, Azure Archive, GCS Archive |
| Cópia fora da AWS (3-2-1) | Backblaze B2 ou Wasabi, com Object Lock |
| Padrão de acesso desconhecido | Intelligent-Tiering / GCS Autoclass, sempre **com regra de expiração** |

---

## 4. Pontos para discussão

1. **Preço baixo por GB esconde a bola de neve.** Quanto mais barata a classe (Deep Archive, Azure Archive, GCS Archive), menor a chance de alguém notar o crescimento na fatura. O controle precisa vir da **política de expiração**, não do preço.
2. **O prazo mínimo é o custo escondido.** O Deep Archive cobra 180 dias, o GCS Archive cobra 365 e o Wasabi cobra 90 *para tudo*. Mandar backups de vida curta para essas classes faz pagar por dados já apagados.
3. **Classes automáticas não resolvem retenção.** O Intelligent-Tiering e o Autoclass otimizam *onde* o dado fica, mas nunca apagam. Sem `Expiration`, o volume continua crescendo, só que mais barato.
4. **Diversificar provedor é proteção, não economia.** Usar B2 ou Wasabi como segunda cópia cobre risco de conta comprometida ou região fora do ar. Mas são duas políticas de retenção para manter alinhadas, e se uma falhar a bola de neve aparece em dobro.

---

## Fontes

- AWS Price List API (S3 e AWS Backup, us-east-1, publicada em 21/11/2026).
- AWS EBS Snapshots Archive, preços: https://docs.aws.amazon.com/ebs/latest/userguide/snapshot-archive-pricing.html
- AWS EBS Snapshots Archive: https://docs.aws.amazon.com/ebs/latest/userguide/snapshot-archive.html
- Google Cloud Storage, preços: https://cloud.google.com/storage/pricing
- Azure Blob Storage, preços (prazos mínimos e reidratação): https://azure.microsoft.com/en-us/pricing/details/storage/blobs/
- Backblaze B2, preços: https://www.backblaze.com/cloud-storage/pricing
- Wasabi, preços: https://wasabi.com/pricing
