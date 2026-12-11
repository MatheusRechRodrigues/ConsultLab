# Perguntas do mesh (para responder pelo celular)

Respostas vão em **issues do GitHub**: cada parte abre um formulário com um campo por pergunta. Dá para salvar e voltar depois editando a issue.

## Responder

1. 📝 [Parte 1: ambiente e posição dos APs](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-1-ambiente-e-aps.yml)
2. 📝 [Parte 2: cabos, mesh e configuração](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-2-backhaul-e-controlador.yml)
3. 📝 [Parte 3: teste de roaming e dados](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-3-roaming-e-dados.yml)
4. 📝 [Parte 4: LGPD e quebra-cabeças](https://github.com/MatheusRechRodrigues/ConsultLab/issues/new?template=mesh-4-lgpd-e-quebra-cabecas.yml)

✅ Checklist antes do piloto: issue **[Mesh] Checklist antes do piloto** (marque os itens tocando neles).

Abaixo estão as mesmas perguntas, só para ler. Toque em **Dica** para abrir.

---

## O ambiente

**1. Qual é a área total (m²) e quantos andares/salas o espaço tem?**

<details><summary>💡 Dica</summary>

Cada U7 Lite cobre ~115 m² em campo aberto. Divida a área por 115 e compare com 3. Sobra ou falta AP?

</details>

**2. Quais paredes são de alvenaria, concreto, drywall ou vidro? Tem divisória metálica, elevador, câmara fria ou estoque com prateleira de metal?**

<details><summary>💡 Dica</summary>

Concreto e metal "comem" o 5 GHz. Desenhe a planta e marque essas barreiras.

</details>

**3. Quais são as zonas que interessam monitorar (recepção, escritório, estoque, sala de reunião...)?**

<details><summary>💡 Dica</summary>

Com 3 APs você tem no máximo 3 zonas confiáveis. Se a resposta tiver 6 zonas, como você agruparia?

</details>

**4. Onde as pessoas ficam paradas e por onde elas passam?**

<details><summary>💡 Dica</summary>

Zona de permanência (mesa) é diferente de corredor (passagem). Isso muda onde o AP deve ficar.

</details>

---

## Posicionamento dos 3 U7 Lite

**5. Onde você colocaria cada AP na planta? Teto ou parede?**

<details><summary>💡 Dica</summary>

O U7 Lite é feito para teto, irradiando para baixo. No centro de cada zona é melhor que no canto da sala.

</details>

**6. Qual a distância entre os APs? Eles se "enxergam" com sinal de pelo menos -65 dBm?**

<details><summary>💡 Dica</summary>

Se for mesh sem cabo, o AP filho precisa de um bom sinal do AP pai. Se estiver longe demais, o mesh fica lento.

</details>

**7. Se um AP cair, as zonas vizinhas cobrem o buraco?**

<details><summary>💡 Dica</summary>

Pense em sobreposição de ~15 a 20% entre as áreas de cobertura.

</details>

**8. Tem tomada/ponto de rede no teto onde você quer colocar cada AP?**

<details><summary>💡 Dica</summary>

O U7 Lite é PoE. Sem cabo de rede até ele, você precisa de injetor PoE + tomada, ou de mesh sem fio.

</details>

---

## Backhaul (como os APs se ligam)

**9. Os 3 APs vão ser cabeados (wired backhaul) ou só o primeiro, com os outros 2 em mesh sem fio?**

<details><summary>💡 Dica</summary>

No mesh sem fio, o AP filho usa parte do rádio de 5 GHz para falar com o pai, e a velocidade cai pela metade ou mais. Cabeado é sempre melhor.

</details>

**10. Qual switch PoE vai alimentar os APs? Ele entrega PoE (802.3af/at) e tem porta 2,5 GbE?**

<details><summary>💡 Dica</summary>

Cada U7 Lite consome até 13 W. Some os 3 e compare com o orçamento PoE do switch.

</details>

**11. Se for mesh sem fio, qual AP é o pai e quais são os filhos? Algum filho fica a dois saltos?**

<details><summary>💡 Dica</summary>

Cada salto a mais derruba de novo a velocidade. Desenhe a árvore: roteador → AP1 → AP2 → AP3 é pior que AP1 → AP2 e AP1 → AP3.

</details>

---

## Controlador e configuração do UniFi

**12. Onde vai rodar o UniFi Network: Cloud Gateway (UCG/UDM), Cloud Key ou software num PC?**

<details><summary>💡 Dica</summary>

Os APs funcionam sem o controlador ligado, mas a coleta de presença precisa dele ligado 24h.

</details>

**13. Quantos SSIDs você vai criar (funcionários, visitantes, IoT)? Qual segurança em cada um (WPA2/WPA3, Enterprise, PPSK)?**

<details><summary>💡 Dica</summary>

Com PPSK ou Enterprise cada pessoa tem sua senha, então dá para ligar a conexão à pessoa mesmo com MAC aleatório.

</details>

**14. Vai ligar 802.11r (Fast Roaming), 802.11k/v e "Minimum RSSI"? Por quê?**

<details><summary>💡 Dica</summary>

11k/v ajudam o celular a trocar para o AP certo (melhora as zonas). O 11r pode deixar a pessoa "presente" depois que ela sai (seção 3.3).

</details>

**15. Que potência de transmissão você vai usar em cada AP (alta, média, baixa)?**

<details><summary>💡 Dica</summary>

Potência alta parece melhor, mas faz o celular grudar num AP longe e mistura as zonas. Para presença, média ou baixa costuma funcionar melhor.

</details>

**16. Quais canais em 5 GHz e 2,4 GHz? Os 3 APs vão usar canais diferentes?**

<details><summary>💡 Dica</summary>

No 2,4 GHz só os canais 1, 6 e 11 não se sobrepõem. Três APs, três canais: encaixa?

</details>

---

## Roaming e zonas (teste prático)

**17. Ande com o celular de uma ponta à outra. Em que ponto ele troca de AP? É o ponto que você esperava?**

<details><summary>💡 Dica</summary>

Veja no UniFi, em Clientes > histórico do aparelho. Anote onde aconteceu cada troca.

</details>

**18. Parado no meio de cada zona, qual é o sinal (dBm) do celular no AP daquela zona?**

<details><summary>💡 Dica</summary>

-50 a -65 dBm é ótimo; abaixo de -75 dBm a zona está mal coberta.

</details>

**19. Um iPhone e um Android se comportam igual no mesmo lugar?**

<details><summary>💡 Dica</summary>

Cada fabricante decide de um jeito quando trocar de AP. Teste os dois.

</details>

**20. Celular com tela desligada por 15 minutos continua aparecendo como conectado?**

<details><summary>💡 Dica</summary>

Isso define o tempo de tolerância antes de marcar "saiu" (a seção 5 sugere 10 min).

</details>

---

## Coleta e uso dos dados

**21. Qual é a pergunta de negócio que o monitoramento responde?**

(Ex.: "quantas pessoas no escritório por hora", "a sala de reunião é usada?", "evacuação: quem está no prédio?")

<details><summary>💡 Dica</summary>

Se não der para responder em uma frase, a coleta vai crescer sem foco, e isso também é problema de LGPD.

</details>

**22. Você precisa saber QUEM está, ou só QUANTOS?**

<details><summary>💡 Dica</summary>

"quantos" permite dados agregados e anônimos, que são muito mais simples na LGPD.

</details>

**23. Home Assistant ou script Python? Onde vai rodar e quem mantém?**

<details><summary>💡 Dica</summary>

Home Assistant é mais rápido para começar; o script dá mais controle sobre o que é guardado.

</details>

**24. De quanto em quanto tempo coletar, e por quanto tempo guardar os dados brutos?**

<details><summary>💡 Dica</summary>

60 s × 3 APs × 30 pessoas × 10 h por dia dá quantas linhas por mês? Calcule e decida a retenção.

</details>

**25. Como você vai ligar aparelho → pessoa (cadastro), e o que fazer com quem tem 2 aparelhos?**

---

## LGPD e pessoas

**26. Qual base legal você usaria (seção 7.1) e por quê?**

**27. Quem vai ter acesso ao painel? O gestor vê nomes ou só números?**

**28. Como os funcionários vão ser avisados? E os visitantes da rede de convidados?**

<details><summary>💡 Dica</summary>

Política interna + aviso no portal de acesso + placa na recepção.

</details>

**29. Se um funcionário pedir "quero ver tudo o que vocês têm sobre mim", você consegue tirar esse relatório?**

**30. O que você NÃO vai fazer com esses dados?**

(Ex.: avaliar produtividade, punir atraso só pelo Wi-Fi.)

---

## Quebra-cabeças (para treinar o raciocínio)

**A.** O escritório tem 30 × 12 m. Desenhe onde ficam os 3 APs para ter 3 zonas de 10 × 12 m. Qual a distância entre o AP do meio e os das pontas? Com mesh sem fio, isso funciona?

**B.** Um funcionário aparece no AP da recepção às 8h02, some às 8h40 e volta às 8h47 no AP do escritório. Ele saiu da empresa ou o celular dormiu? Que regra você criaria para decidir?

**C.** O painel mostra 45 aparelhos conectados, mas só há 30 pessoas. Liste pelo menos 3 explicações possíveis e como verificar cada uma.

**D.** O AP do estoque quase não tem clientes, mas você sabe que tem gente trabalhando lá. O que pode estar acontecendo (pense em potência, barreiras, sticky client, celular no armário)?

**E.** Um visitante conectado à rede de convidados aparece na zona do escritório. Ele está mesmo lá, ou o celular grudou num AP mais distante? Como você confirmaria sem câmera?

---

⬅️ [Voltar ao estudo completo](Estudo%20-%20Monitoramento%20de%20presenca%20com%20Wi-Fi%20mesh%20U7%20Lite.md)
