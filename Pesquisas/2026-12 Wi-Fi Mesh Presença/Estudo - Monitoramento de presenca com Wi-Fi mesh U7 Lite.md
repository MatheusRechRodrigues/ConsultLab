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

São 30 perguntas com dica, 5 quebra-cabeças e um checklist antes do piloto. Elas ficam num arquivo próprio, pensado para ler no celular:

👉 [Perguntas - responder pelo celular](Perguntas%20-%20responder%20pelo%20celular.md)

Para responder, use os formulários de issue (um por parte):

- [Parte 1: ambiente e posição dos APs](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-1-ambiente-e-aps.yml)
- [Parte 2: cabos, mesh e configuração](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-2-backhaul-e-controlador.yml)
- [Parte 3: teste de roaming e dados](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-3-roaming-e-dados.yml)
- [Parte 4: LGPD e quebra-cabeças](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-4-lgpd-e-quebra-cabecas.yml)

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
