# Estudo: monitorar pessoas com uma rede Wi-Fi mesh de 3 Ubiquiti U7 Lite

Pedido do Matheus em 10/12/2026: "como podemos monitorar pessoas usando uma rede wifi no modelo mesh da ubiquiti u7 lite" (3 unidades).
Leitura adotada: monitoramento de **presença, ocupação e fluxo de pessoas** em um ambiente (ex.: empresa/escritório), não vigilância de conteúdo de navegação.

---

## 1. Resposta curta

Com 3 U7 Lite e o UniFi Network dá para saber, com boa confiabilidade:

- **quem (qual aparelho) está na rede agora**, desde quando e há quanto tempo;
- **perto de qual dos 3 APs** cada aparelho está (zona/sala, não ponto exato);
- **entradas, saídas e trocas de AP (roaming)** com horário, que viram relatório de presença, ocupação por zona e horários de pico.

O que **não** dá para fazer com esse hardware:

- detectar pessoas **sem celular** (Wi-Fi sensing/CSI): o U7 Lite não expõe esses dados;
- localização precisa (metro a metro): com 3 APs a precisão realista é **por zona**, com erro de vários metros;
- contar com segurança quem **não está conectado** (visitantes que só passam): a randomização de MAC dos celulares distorce essa contagem.

Para pessoas sem celular, o caminho é somar sensores baratos (mmWave/PIR ou ESP32), descritos na seção 6.

---

## 2. O hardware: U7 Lite

| Item | U7 Lite |
|---|---|
| Padrão | Wi-Fi 7 (802.11be) |
| Rádios | 2,4 GHz (2x2) + 5 GHz (2x2). **Sem 6 GHz** |
| Velocidade máx. | 4,3 Gbps (5 GHz) / 688 Mbps (2,4 GHz) |
| Cobertura (fabricante) | ~115 m² por AP |
| Clientes | 200+ por AP |
| Uplink / energia | 1x 2,5 GbE, PoE, 13 W máx. |
| Roaming | 802.11k/v/r, band steering |
| Rádio dedicado de varredura, Bluetooth | Não listados na ficha técnica |

Consequências para o estudo:

- **3 APs cobrem algo como 300 a 350 m²** em ambiente comum. Cada AP vira uma "zona" de presença.
- O ideal é que os APs fiquem **cabeados** (wired backhaul). Em mesh sem fio, o próprio link entre APs ocupa rádio e os APs costumam ficar mais próximos, o que piora a separação das zonas.
- Não há rádio de monitoramento separado nem Bluetooth, então nada de beacons BLE ou escaneamento passivo contínuo pelo AP.

Fonte: [ficha técnica U7 Lite](https://techspecs.ui.com/unifi/wifi/u7-lite), [review LazyAdmin](https://lazyadmin.nl/home-network/unifi-u7-lite-review/), [review Dong Knows](https://dongknows.com/ubiquiti-u7-lite-access-point-review/).

---

## 3. O que o UniFi Network entrega nativamente

Os APs só funcionam com um controlador UniFi (UniFi Network em um Cloud Gateway/UDM, Cloud Key, ou o software instalado num PC/servidor). É dele que saem os dados.

### 3.1 Na interface (sem programar)

- **Lista de clientes**: nome/MAC, IP, AP conectado, sinal (dBm), canal, banda, tempo conectado, tráfego.
- **Histórico do cliente**: conexões, desconexões e roaming entre APs, com horário.
- **Insights / estatísticas**: número de clientes por AP e por rede ao longo do tempo.
- **Topologia**: qual cliente está em qual AP.

Isso já resolve "quem está na empresa agora" e "por onde passou", mas é manual e o histórico tem retenção limitada.

### 3.2 Por API (para automatizar)

Há dois caminhos:

1. **API oficial (Integrations / Local Network API)**: gerada em *UniFi Network > Settings > Integrations*, com chave de API (`X-API-KEY`). A documentação fica dentro do próprio controlador e cobre sites, dispositivos e clientes. A Ubiquiti também tem a **Site Manager API** (nuvem, unifi.ui.com), voltada a saúde e status de vários sites, não a presença fina. ([artigo Ubiquiti](https://help.ui.com/hc/en-us/articles/30076656117655), [cliente PHP para a API oficial](https://artofwifi.net/blog/php-client-for-official-unifi-network-application-api))
2. **API "clássica" (não documentada oficialmente)**, usada pela maioria das integrações há anos: lista de clientes ativos com AP, RSSI/sinal e "visto por último", eventos de conexão/roaming/desconexão e um **WebSocket** com eventos em tempo real. É mais completa para presença, mas pode mudar entre versões do UniFi Network.

> A conferir no controlador real: na versão instalada, quais campos a API oficial já traz por cliente (AP de uplink, sinal). Se faltar algo, usar a API clássica.

### 3.3 Home Assistant (caminho mais rápido para um piloto)

A integração oficial **UniFi Network** do Home Assistant ([documentação](https://www.home-assistant.io/integrations/unifi)):

- recebe dados por **push via WebSocket**, quase em tempo real;
- cria um `device_tracker` por cliente (em casa / fora);
- marca "fora" **300 s depois do último contato** (configurável);
- permite escolher **quais clientes e quais SSIDs** rastrear e ignorar MACs aleatórios;
- cria sensor de **número de clientes por rede Wi-Fi**.

Alertas da própria documentação: precisa de usuário **local** do UniFi OS (login na nuvem Ubiquiti não funciona); o **802.11r (Fast Roaming)** pode deixar o aparelho "presente" depois de sair; e a **randomização de MAC** quebra a presença se o MAC mudar.

Outras integrações existentes: [ha-unifi-insights](https://github.com/ruaan-deysel/ha-unifi-insights), [Hubitat](https://docs2.hubitat.com/en/apps/unifi-network-integration), [conector Elastic/Kibana](https://www.elastic.co/docs/reference/kibana/connectors-kibana/unifi-action-type), CLIs em Rust/Python ([unifi-network-api](https://github.com/tmcpro/unifi-network-api)).

---

## 4. As quatro técnicas, comparadas

| Técnica | Mede | Precisa de celular? | Funciona no U7 Lite? | Precisão | Esforço |
|---|---|---|---|---|---|
| **A. Clientes associados** | Quem está na rede, entrada/saída | Sim, conectado | **Sim, nativo** | Alta para presença; minutos de atraso | Baixo |
| **B. Zona por AP / RSSI** | Em qual área o aparelho está | Sim, conectado | **Sim** (AP + sinal) | Por zona; trilateração ±5 a 10 m | Médio |
| **C. Probe requests** | Aparelhos que passam sem conectar | Sim, com Wi-Fi ligado | **Não exposto** pelo UniFi | Baixa (MAC aleatório) | Alto, hardware extra |
| **D. Wi-Fi sensing (CSI)** | Movimento/presença do corpo | **Não** | **Não** | Boa para "tem alguém se mexendo" | Alto, hardware extra |

### A. Clientes associados (base de tudo)

Cada celular/notebook conectado aparece com MAC, AP e horário. Um script que lê a lista a cada 30 a 60 s (ou escuta o WebSocket) gera:

- **check-in**: primeira vez que o aparelho aparece no dia;
- **check-out**: sumiu por mais de X minutos (ex.: 10);
- **tempo de permanência** e **ocupação por hora**.

Limitações práticas:

- celular em economia de energia **desconecta o Wi-Fi** em repouso (iPhone e Android fazem isso), gerando falsas saídas. Por isso o tempo de tolerância de 5 a 15 min;
- um funcionário pode ter 2 aparelhos (celular + notebook): é preciso **cadastrar aparelho → pessoa**;
- quem não conecta na rede não existe para o sistema.

### B. Localização por AP e RSSI

- **Zona por AP**: "está mais perto do AP da recepção / do escritório / do estoque". É o nível confiável. Problema: aparelhos "grudam" num AP mais longe (sticky client), principalmente sem 802.11k/v ou com mesh sem fio.
- **RSSI**: o controlador mostra o sinal do cliente **no AP em que ele está conectado**. Trilateração de verdade exige o sinal do mesmo aparelho visto pelos 3 APs ao mesmo tempo, o que o UniFi não entrega de forma padrão. Na prática, com 3 APs, o resultado é **zona com confiança média**, não mapa de calor por pessoa.
- Melhora a precisão: APs cabeados, potência de transmissão **média/baixa** (zonas mais definidas), "Minimum RSSI" ajustado e 802.11k/v ligados.

### C. Contagem por probe requests

Celulares com Wi-Fi ligado enviam "probe requests" procurando redes. Sensores especializados capturam isso para estimar quantas pessoas passam.

- Desde **iOS 14 e Android 10** os celulares usam **MAC aleatório** nos probes e, muitas vezes, trocam esse MAC a cada varredura. Um mesmo celular vira vários "aparelhos", e a contagem infla.
- A pesquisa acadêmica tenta compensar com "impressão digital" dos pacotes, taxa de probes ou aprendizado de máquina; os resultados servem para **estimativa de multidão**, não para contagem exata nem identificação. ([Politecnico di Torino](https://iris.polito.it/retrieve/handle/11583/2972106/606040), [RateCount, 2025](https://arxiv.org/html/2507.03873v1), [crowd monitoring tolerante a MAC aleatório](https://arxiv.org/pdf/2112.02161), [TUM](https://portal.fis.tum.de/en/publications/characterizing-wi-fi-probing-behavior-for-privacy-preserving-crow/))
- O UniFi **não oferece** um fluxo de probes de aparelhos não conectados. Para isso seria preciso hardware à parte (placa em modo monitor, ESP32, Raspberry Pi) e, juridicamente, é a técnica **mais delicada** (coleta de quem nem sabe que está sendo medido).

**MAC aleatório na rede da empresa (não nos probes):** iPhone e Android usam um "endereço privado" **por rede**, normalmente fixo para aquela rede. Então, depois de conectado, o aparelho costuma manter o mesmo MAC e o método A funciona. Exceções: modo "rotativo" do iOS 18+ e a opção "não persistente" do Android, que trocam o MAC de tempos em tempos. Soluções: pedir ao funcionário para desligar o endereço privado só na rede da empresa, ou usar **autenticação por usuário** (WPA2/3-Enterprise com RADIUS, ou PPSK, que o U7 Lite suporta), que liga a conexão à pessoa mesmo se o MAC mudar.

### D. Wi-Fi sensing / CSI (pessoas sem celular)

O corpo humano altera o sinal Wi-Fi entre transmissor e receptor. Lendo o **CSI** (Channel State Information) dá para detectar presença, movimento e até respiração, sem a pessoa carregar nada. O padrão **IEEE 802.11bf** (2025) formaliza isso. ([802.11bf, arXiv 2025](https://arxiv.org/html/2507.22591v2), [NIST](https://www.nist.gov/node/1742991))

- **U7 Lite: não suporta para uso do cliente.** O firmware UniFi é fechado e não expõe CSI nem recurso de "motion sensing". Até a data deste estudo não há anúncio da Ubiquiti nesse sentido.
- Onde existe: roteadores com tecnologia de terceiros (ex.: soluções tipo "Wi-Fi Motion" vendidas por operadoras), placas **ESP32** com captura de CSI (projetos abertos), e placas Intel/Atheros antigas com firmware modificado, usadas em pesquisa.
- Se o objetivo for detectar pessoas sem celular, sai mais barato e mais preciso usar **sensores de presença mmWave** (radar 24/60 GHz, R$ 30 a 150 cada) ou PIR, um por sala.

---

## 5. Arquitetura sugerida para um piloto

```
[3x U7 Lite] --PoE--> [switch PoE] --> [Controlador UniFi (Cloud Gateway / Cloud Key / PC)]
                                              |
                          API / WebSocket (chave local, só leitura)
                                              |
                     [Coletor: Home Assistant  OU  script Python agendado]
                                              |
                     [Banco (SQLite/Postgres) com retenção curta]
                                              |
                [Painel: ocupação por zona/hora, agregado, sem nome por padrão]
```

Passos:

1. **Rede**: SSID "Funcionários" (de preferência WPA-Enterprise ou PPSK por pessoa) e SSID "Visitantes" separado, com portal de aceite.
2. **Controlador**: criar usuário local **somente leitura** e chave de API.
3. **Coletor**: Home Assistant (zero código, já tem presença e contagem por SSID) ou script Python que lê a lista de clientes a cada 60 s e grava `(hora, mac_pseudonimizado, ap, rssi)`.
4. **Regras**: entrada = primeira detecção no dia; saída = ausente há 10 min; zona = AP conectado.
5. **Painel**: ocupação por zona e por hora (agregado). Visão individual só para a finalidade definida (ex.: registro de presença), com acesso restrito.
6. **Calibração**: andar com um celular por cada sala, anotar AP e sinal, ajustar potência dos APs até cada zona ficar bem separada.

Esboço do coletor (Python, API clássica; validar caminhos na versão do controlador):

```python
import hashlib, sqlite3, time, requests

BASE = "https://IP-DO-CONTROLADOR"          # UniFi OS
SITE = "default"
SAL  = "trocar-por-um-segredo"               # para pseudonimizar o MAC

s = requests.Session(); s.verify = False      # usar certificado válido em produção
s.post(f"{BASE}/api/auth/login", json={"username": "leitura", "password": "..."})

db = sqlite3.connect("presenca.db")
db.execute("create table if not exists amostra(ts int, cliente text, ap text, rssi int)")

while True:
    r = s.get(f"{BASE}/proxy/network/api/s/{SITE}/stat/sta").json()["data"]
    agora = int(time.time())
    for c in r:
        if c.get("is_wired"):
            continue
        cid = hashlib.sha256((SAL + c["mac"]).encode()).hexdigest()[:16]
        db.execute("insert into amostra values (?,?,?,?)",
                   (agora, cid, c.get("ap_mac"), c.get("rssi")))
    db.commit()
    time.sleep(60)
```

Custo de software: zero (UniFi Network, Home Assistant e Python são gratuitos). Custo extra só se quiser sensores mmWave para quem não tem celular.

---

## 6. Limites de precisão (expectativa realista)

| Pergunta | Resposta com 3 U7 Lite |
|---|---|
| Quantas pessoas com celular conectado estão aqui agora? | Boa estimativa (erro principal: pessoas com 2 aparelhos ou sem Wi-Fi ligado) |
| Fulano chegou e saiu a que horas? | Bom, com atraso de 5 a 15 min e falsas saídas eventuais |
| Em qual sala/área a pessoa está? | Razoável **por zona de AP**; ruim dentro da mesma zona |
| Mapa de calor do fluxo | Só agregado por zona e hora |
| Pessoas sem celular / visitantes não conectados | **Não** (precisa de sensor extra) |
| Ponto de registro de jornada oficial | **Não recomendado** como única fonte (falhas de Wi-Fi geram registros errados) |

---

## 7. LGPD e consentimento (Brasil)

Monitorar presença por Wi-Fi trata **dado pessoal**: o MAC ligado a um funcionário, o horário e a localização aproximada identificam uma pessoa. Por isso a LGPD (Lei 13.709/2018) se aplica integralmente.

### 7.1 Base legal

- **Funcionários**: o **consentimento é fraco** na relação de emprego, porque há subordinação (dificilmente é "livre"). As bases mais adequadas são:
  - **cumprimento de obrigação legal** (art. 7º, II), se a finalidade for controle de jornada, que tem regras próprias (Portaria MTP 671/2021). Wi-Fi não é sistema de ponto homologado, então só serve como apoio;
  - **legítimo interesse** (art. 7º, IX e art. 10), para segurança, ocupação de espaços e evacuação, com **teste de balanceamento** documentado (LIA), conforme o [guia de legítimo interesse da ANPD (2024)](https://www.gov.br/anpd).
- **Visitantes na rede de convidados**: aviso claro no **portal de acesso (captive portal)** e placas. Se for usado para marketing, aí sim consentimento específico.
- **Probe requests de quem não conecta**: a pessoa não sabe que é medida. Só se justifica **agregado, anonimizado na coleta** e com aviso no local. É o cenário de maior risco.

### 7.2 Princípios que mais pesam (art. 6º)

- **Finalidade**: escrever para que serve (ex.: "ocupação de salas e segurança"), e não usar para outra coisa (ex.: avaliar produtividade) sem nova análise.
- **Necessidade**: coletar o mínimo. Zona por AP e não posição fina; contagem agregada quando a finalidade permitir.
- **Transparência**: política interna, aviso aos funcionários e placas para visitantes.
- **Segurança**: acesso restrito ao painel, MAC pseudonimizado (hash com segredo), banco protegido.

### 7.3 Boas práticas recomendadas

1. **Relatório de Impacto (RIPD)** antes de ligar, porque é monitoramento sistemático de empregados ([nota técnica ANPD sobre monitoramento](https://www.gov.br/anpd/pt-br/documentos-e-publicacoes/documentos-de-publicacoes/nota-tecnica-no-19-2023-fis-cgf-anpd.pdf/@@download/file)).
2. **Política interna** assinada/divulgada: o que é coletado, para quê, por quanto tempo, quem vê.
3. **Agregar por padrão**: painel mostra "12 pessoas na zona B", não "João está na zona B". Visão individual só com motivo e registro de acesso.
4. **Retenção curta**: dados brutos por 30 a 90 dias; depois, só agregados.
5. **Nada de monitorar fora do expediente** nem aparelhos pessoais em rede pessoal. Usar só a rede da empresa.
6. **Não monitorar conteúdo** (sites, apps). Isso é outro nível de intrusão e não faz parte deste estudo.
7. **Direitos do titular**: canal para o funcionário pedir acesso ou correção, e encarregado (DPO) definido.
8. Envolver **jurídico/RH** e, se houver, o **sindicato** ou a convenção coletiva.

A Justiça do Trabalho aceita monitoramento de meios da empresa quando há **ciência prévia** e proporcionalidade, mas condena controle excessivo ou vexatório ([Âmbito Jurídico: limites do monitoramento](https://ambitojuridico.com.br/?p=9069285), [TRT-9](https://trt9.jus.br/portal/arquivos/8710496)).

> Este capítulo é orientação técnica, não parecer jurídico. Validar com o advogado/DPO antes de implantar.

---

## 8. Recomendação

1. **Começar pelo método A + B** (clientes conectados e zona por AP), que funciona hoje com os 3 U7 Lite, custo zero e baixo risco técnico.
2. Piloto de **2 semanas** com Home Assistant ou o script acima, **só com voluntários** cadastrados e painel agregado.
3. Fazer o **RIPD e a política interna** antes de estender a todos.
4. Se precisar detectar pessoas **sem celular**, adicionar sensores **mmWave** por sala, em vez de tentar Wi-Fi sensing no U7 Lite (não suportado).
5. Evitar contagem por probe requests, salvo necessidade clara de fluxo de público e com anonimização na coleta.
6. Antes de comprar ou instalar qualquer coisa, responder as **perguntas da seção 9**: elas definem posição dos APs, backhaul, configuração e regras de dados.

## 9. Perguntas para resolver (exercício de projeto)

Perguntas para o Matheus pensar e responder antes de montar a rede. Cada uma tem uma **dica** do que observar. Anote a resposta embaixo de cada pergunta (no campo "Minha resposta"); elas viram o projeto da rede mesh.

### 9.1 O ambiente

1. **Qual é a área total (m²) e quantos andares/salas o espaço tem?**
   Dica: cada U7 Lite cobre ~115 m² em campo aberto. Divida a área por 115 e compare com 3. Sobra ou falta AP?
   Minha resposta:
2. **Quais paredes são de alvenaria, concreto, drywall ou vidro? Tem divisória metálica, elevador, câmara fria ou estoque com prateleira de metal?**
   Dica: concreto e metal "comem" o 5 GHz. Desenhe a planta e marque essas barreiras.
   Minha resposta:
3. **Quais são as zonas que interessam monitorar (recepção, escritório, estoque, sala de reunião...)?**
   Dica: com 3 APs você tem no máximo 3 zonas confiáveis. Se a resposta tiver 6 zonas, como você agruparia?
   Minha resposta:
4. **Onde as pessoas ficam paradas e por onde elas passam?**
   Dica: zona de permanência (mesa) é diferente de corredor (passagem). Isso muda onde o AP deve ficar.
   Minha resposta:

### 9.2 Posicionamento dos 3 U7 Lite

5. **Onde você colocaria cada AP na planta? Teto ou parede?**
   Dica: o U7 Lite é feito para teto, irradiando para baixo. No centro de cada zona é melhor que no canto da sala.
   Minha resposta:
6. **Qual a distância entre os APs? Eles se "enxergam" com sinal de pelo menos -65 dBm?**
   Dica: se for mesh sem cabo, o AP filho precisa de um bom sinal do AP pai. Se estiver longe demais, o mesh fica lento.
   Minha resposta:
7. **Se um AP cair, as zonas vizinhas cobrem o buraco?**
   Dica: pense em sobreposição de ~15 a 20% entre as áreas de cobertura.
   Minha resposta:
8. **Tem tomada/ponto de rede no teto onde você quer colocar cada AP?**
   Dica: o U7 Lite é PoE. Sem cabo de rede até ele, você precisa de injetor PoE + tomada, ou de mesh sem fio.
   Minha resposta:

### 9.3 Backhaul (como os APs se ligam)

9. **Os 3 APs vão ser cabeados (wired backhaul) ou só o primeiro, com os outros 2 em mesh sem fio?**
   Dica: no mesh sem fio, o AP filho usa parte do rádio de 5 GHz para falar com o pai, e a velocidade cai pela metade ou mais. Cabeado é sempre melhor.
   Minha resposta:
10. **Qual switch PoE vai alimentar os APs? Ele entrega PoE (802.3af/at) e tem porta 2,5 GbE?**
    Dica: cada U7 Lite consome até 13 W. Some os 3 e compare com o orçamento PoE do switch.
    Minha resposta:
11. **Se for mesh sem fio, qual AP é o pai e quais são os filhos? Algum filho fica a dois saltos?**
    Dica: cada salto a mais derruba de novo a velocidade. Desenhe a árvore: roteador → AP1 → AP2 → AP3 é pior que AP1 → AP2 e AP1 → AP3.
    Minha resposta:

### 9.4 Controlador e configuração do UniFi

12. **Onde vai rodar o UniFi Network: Cloud Gateway (UCG/UDM), Cloud Key ou software num PC?**
    Dica: os APs funcionam sem o controlador ligado, mas a coleta de presença precisa dele ligado 24h.
    Minha resposta:
13. **Quantos SSIDs você vai criar (funcionários, visitantes, IoT)? Qual segurança em cada um (WPA2/WPA3, Enterprise, PPSK)?**
    Dica: com PPSK ou Enterprise cada pessoa tem sua senha, então dá para ligar a conexão à pessoa mesmo com MAC aleatório.
    Minha resposta:
14. **Vai ligar 802.11r (Fast Roaming), 802.11k/v e "Minimum RSSI"? Por quê?**
    Dica: 11k/v ajudam o celular a trocar para o AP certo (melhora as zonas). O 11r pode deixar a pessoa "presente" depois que ela sai (seção 3.3).
    Minha resposta:
15. **Que potência de transmissão você vai usar em cada AP (alta, média, baixa)?**
    Dica: potência alta parece melhor, mas faz o celular grudar num AP longe e mistura as zonas. Para presença, média ou baixa costuma funcionar melhor.
    Minha resposta:
16. **Quais canais em 5 GHz e 2,4 GHz? Os 3 APs vão usar canais diferentes?**
    Dica: no 2,4 GHz só os canais 1, 6 e 11 não se sobrepõem. Três APs, três canais: encaixa?
    Minha resposta:

### 9.5 Roaming e zonas (teste prático)

17. **Ande com o celular de uma ponta à outra. Em que ponto ele troca de AP? É o ponto que você esperava?**
    Dica: veja no UniFi, em Clientes > histórico do aparelho. Anote onde aconteceu cada troca.
    Minha resposta:
18. **Parado no meio de cada zona, qual é o sinal (dBm) do celular no AP daquela zona?**
    Dica: -50 a -65 dBm é ótimo; abaixo de -75 dBm a zona está mal coberta.
    Minha resposta:
19. **Um iPhone e um Android se comportam igual no mesmo lugar?**
    Dica: cada fabricante decide de um jeito quando trocar de AP. Teste os dois.
    Minha resposta:
20. **Celular com tela desligada por 15 minutos continua aparecendo como conectado?**
    Dica: isso define o tempo de tolerância antes de marcar "saiu" (a seção 5 sugere 10 min).
    Minha resposta:

### 9.6 Coleta e uso dos dados

21. **Qual é a pergunta de negócio que o monitoramento responde?** (Ex.: "quantas pessoas no escritório por hora", "a sala de reunião é usada?", "evacuação: quem está no prédio?")
    Dica: se não der para responder em uma frase, a coleta vai crescer sem foco, e isso também é problema de LGPD.
    Minha resposta:
22. **Você precisa saber QUEM está, ou só QUANTOS?**
    Dica: "quantos" permite dados agregados e anônimos, que são muito mais simples na LGPD.
    Minha resposta:
23. **Home Assistant ou script Python? Onde vai rodar e quem mantém?**
    Dica: Home Assistant é mais rápido para começar; o script dá mais controle sobre o que é guardado.
    Minha resposta:
24. **De quanto em quanto tempo coletar, e por quanto tempo guardar os dados brutos?**
    Dica: 60 s × 3 APs × 30 pessoas × 10 h por dia dá quantas linhas por mês? Calcule e decida a retenção.
    Minha resposta:
25. **Como você vai ligar aparelho → pessoa (cadastro), e o que fazer com quem tem 2 aparelhos?**
    Minha resposta:

### 9.7 LGPD e pessoas

26. **Qual base legal você usaria (seção 7.1) e por quê?**
    Minha resposta:
27. **Quem vai ter acesso ao painel? O gestor vê nomes ou só números?**
    Minha resposta:
28. **Como os funcionários vão ser avisados? E os visitantes da rede de convidados?**
    Dica: política interna + aviso no portal de acesso + placa na recepção.
    Minha resposta:
29. **Se um funcionário pedir "quero ver tudo o que vocês têm sobre mim", você consegue tirar esse relatório?**
    Minha resposta:
30. **O que você NÃO vai fazer com esses dados?** (Ex.: avaliar produtividade, punir atraso só pelo Wi-Fi.)
    Minha resposta:

### 9.8 Quebra-cabeças (para treinar o raciocínio)

- **A.** O escritório tem 30 × 12 m. Desenhe onde ficam os 3 APs para ter 3 zonas de 10 × 12 m. Qual a distância entre o AP do meio e os das pontas? Com mesh sem fio, isso funciona?
- **B.** Um funcionário aparece no AP da recepção às 8h02, some às 8h40 e volta às 8h47 no AP do escritório. Ele saiu da empresa ou o celular dormiu? Que regra você criaria para decidir?
- **C.** O painel mostra 45 aparelhos conectados, mas só há 30 pessoas. Liste pelo menos 3 explicações possíveis e como verificar cada uma.
- **D.** O AP do estoque quase não tem clientes, mas você sabe que tem gente trabalhando lá. O que pode estar acontecendo (pense em potência, barreiras, sticky client, celular no armário)?
- **E.** Um visitante conectado à rede de convidados aparece na zona do escritório. Ele está mesmo lá, ou o celular grudou num AP mais distante? Como você confirmaria sem câmera?

### 9.9 Checklist antes do piloto

- [ ] Planta desenhada com zonas, barreiras e posição dos 3 APs
- [ ] Backhaul decidido (cabo ou mesh) e switch PoE conferido
- [ ] Controlador escolhido e ligado 24h
- [ ] SSIDs, segurança, canais e potência definidos
- [ ] Teste de roaming feito com iPhone e Android (perguntas 17 a 20)
- [ ] Pergunta de negócio escrita em uma frase (pergunta 21)
- [ ] Base legal, aviso aos funcionários e retenção definidos (seção 7)
- [ ] Voluntários do piloto escolhidos

---

## 10. Fontes

- Ubiquiti, ficha técnica U7 Lite: https://techspecs.ui.com/unifi/wifi/u7-lite
- Ubiquiti, Getting Started with the Official UniFi API: https://help.ui.com/hc/en-us/articles/30076656117655
- Home Assistant, integração UniFi Network: https://www.home-assistant.io/integrations/unifi
- Art of WiFi, cliente PHP da API oficial: https://artofwifi.net/blog/php-client-for-official-unifi-network-application-api
- ha-unifi-insights: https://github.com/ruaan-deysel/ha-unifi-insights
- LazyAdmin, review U7 Lite: https://lazyadmin.nl/home-network/unifi-u7-lite-review/
- Dong Knows, review U7 Lite: https://dongknows.com/ubiquiti-u7-lite-access-point-review/
- 802.11bf Multiband Passive Sensing (2025): https://arxiv.org/html/2507.22591v2
- RateCount, contagem por probes (2025): https://arxiv.org/html/2507.03873v1
- Crowd monitoring tolerante a MAC aleatório: https://arxiv.org/pdf/2112.02161
- Politecnico di Torino, probes e randomização: https://iris.polito.it/retrieve/handle/11583/2972106/606040
- ANPD, Nota Técnica 19/2023: https://www.gov.br/anpd/pt-br/documentos-e-publicacoes/documentos-de-publicacoes/nota-tecnica-no-19-2023-fis-cgf-anpd.pdf/@@download/file
- Âmbito Jurídico, monitoramento de empregados e LGPD: https://ambitojuridico.com.br/?p=9069285
- Data Privacy Brasil, legítimo interesse na LGPD: https://www.dataprivacybr.org/wp-content/uploads/2021/10/O-legitimo-interesse-na-LGPD.pdf
