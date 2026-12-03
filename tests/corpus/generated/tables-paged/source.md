---
# Ground truth of out/chrome.pdf, printed by Chrome from chrome.html (not a pandoc source).
# Tables cut by page breaks, in the style of a Google Docs export (achado 043): a table with
# a repeated `thead` and a colour column of empty cells, and a table without a header on the
# next page. The Markdown below was derived from chrome.html, not from pdfsift's output.
lang: pt-BR
---

# 1. Níveis de prioridade

1.1. Toda demanda recebe um nível de prioridade no momento do cadastro. O nível orienta a ordem de atendimento e é revisto sempre que o prazo ou o impacto da demanda mudar, sem que a equipe precise consultar planilhas paralelas.

1.1a. O cadastro é feito pelo próprio solicitante e conferido pelo responsável da equipe no primeiro dia útil seguinte. Quando o solicitante não souber qual nível usar, deixa o campo em branco e o responsável escolhe com base nas descrições da tabela abaixo.

1.2. Os níveis estão na tabela abaixo. A coluna de cor indica a etiqueta usada no quadro de acompanhamento, e a última coluna descreve quando o nível se aplica.

| Nível | Cor | Utilização |
|---|---|---|
| N0. Urgente | | Demanda que exige atendimento imediato, como a queda de um serviço em produção. Interrompe o que a equipe estiver fazendo. |
| N1. Data fixa | | Demanda com data específica de entrega. Exemplo: atendimento de nova exigência legal com prazo final. |
| N2. Padrão | | Demanda convencional, sem prazo especial. |
| N3. Intangível | | Demanda que não entrega nova funcionalidade e pode ser feita por último. Exemplo: melhoria técnica, troca de versão de servidor e manutenção periódica de banco de dados. |
| N4. Sugestão | | Ideia registrada para avaliação futura, sem compromisso de atendimento. |
| N5. Revisão | | Demanda que volta à fila depois de uma entrega reprovada e mantém o nível original até nova avaliação. |
| N6. Arquivada | | Demanda encerrada sem atendimento, mantida apenas para consulta. |
| N7. Bloqueada | | Demanda que depende de uma resposta externa e não pode andar enquanto ela não chegar. Deve ser revista toda semana. |
| N8. Em análise | | Demanda ainda sem nível definido. |
| N9. Repetida | | Demanda igual a outra já cadastrada, a ser unificada com ela. |
| N10. Estudo | | Levantamento prévio, feito antes de a demanda receber um nível definitivo. |
| N11. Rotina | | Atividade que se repete em datas conhecidas e já tem dono, como o fechamento do mês, a conferência das listas e o envio dos relatórios de acompanhamento. |
| N12. Auditoria | | Pedido de verificação feito por área externa, com data marcada. |
| N13. Treinamento | | Preparação ou participação em treinamento. |

1.3. Quando duas demandas tiverem o mesmo nível, vale a ordem de chegada. A única exceção é a de nível N0, que passa na frente de todas as outras.

# 2. Rótulos de apoio

2.0. Os rótulos de apoio foram criados depois dos níveis, quando a equipe percebeu que várias demandas paradas pelo mesmo motivo eram tratadas de formas diferentes, e que o motivo da parada se perdia nas conversas.

2.0a. Cada rótulo deve ser aplicado pela pessoa que mudou a situação da demanda, no mesmo dia da mudança, e removido por ela quando a situação deixar de valer.

2.0b. A equipe revisa os rótulos todas as segundas-feiras, antes da reunião de planejamento, e corrige os que estiverem desatualizados.

2.1. Além do nível, a demanda pode receber rótulos de apoio, que descrevem a situação em que ela está e não alteram a ordem de atendimento.

| Rótulo | Utilização |
|---|---|
| **Aguardando** | Indica que a demanda está pronta para a próxima fase, mas ainda não foi liberada para ela. |
| **Chamado** | Atendimento de chamado aberto por um usuário ou pela equipe de suporte. |
| **Cancelada** | Encerra a demanda sem que ela chegue a ser entregue. |
| **Ajuste** | A demanda precisou voltar para ajuste ou correção depois de revisada. |
| **Documentação** | Registro de atividades que envolvem documentação técnica, páginas de consulta, vídeos, tutoriais e similares. |
| **Pausada** | Indica que o andamento da demanda foi parado. Refere-se à ação de interromper temporariamente uma atividade em curso, sem previsão de retorno. |
| **Reunião** | Registro de reuniões de rotina, alinhamento, análise, decisão, status, planejamento e retorno. |
| **Espera** | O motivo da pausa é uma nova ordem de prioridades, e a demanda pode ser retomada a qualquer momento. |
| **Revisada** | Demanda cuja entrega já passou pela revisão final da equipe e aguarda apenas a publicação. |
| **Publicada** | Demanda já entregue e em uso, mantida na lista até o fechamento mensal do quadro. |
| **Fechada** | Demanda que passou pelo fechamento mensal e só pode ser consultada, nunca alterada. |
| **Orçamento** | Demanda que depende de aprovação de verba e fica parada até que a área financeira responda ao pedido feito pela equipe. |
| **Contrato** | Demanda ligada a um contrato em vigor. |
| **Legal** | Demanda que exige parecer da área jurídica antes de qualquer entrega ao solicitante. |
| **Segurança** | Demanda que trata de vulnerabilidade, acesso indevido ou perda de dados, e deve ser comunicada ao responsável pela segurança no mesmo dia. |
| **Interna** | Demanda aberta pela própria equipe, sem solicitante externo. |
| **Externa** | Demanda aberta por solicitante de fora da equipe. |
| **Cliente** | Demanda cujo solicitante é um cliente final e que, por isso, tem o retorno acompanhado pela área comercial. |
| **Parceiro** | Demanda aberta por empresa parceira, sob contrato de integração. |
| **Piloto** | Demanda que será testada com um grupo pequeno de usuários antes de valer para todos, e que só se encerra depois do relato desse grupo. |
| **Reaberta** | Demanda encerrada que voltou à fila. |
| **Duplicada** | Demanda igual a outra, mantida apenas por referência cruzada. |
| **Migração** | Demanda que move dados ou rotinas de um sistema para outro e precisa de janela de manutenção combinada com os usuários afetados. |
| **Homologação** | Demanda entregue em ambiente de teste, aguardando que o solicitante confirme que o resultado é o esperado antes da publicação definitiva para todos os usuários. |
| **Retrabalho** | Demanda cuja entrega foi recusada e precisa ser refeita, mantendo o histórico da primeira tentativa para consulta posterior e para o cálculo do tempo gasto. |
| **Planejada** | Demanda já incluída no plano do período, com responsável e data de início definidos. |
| **Antecipada** | Demanda trazida de um período futuro porque a equipe teve folga na capacidade e o solicitante concordou com a antecipação do trabalho. |
| **Adiada** | Demanda empurrada para um período seguinte por falta de capacidade, com nova data combinada com o solicitante. |
| **Dependente** | Demanda que só pode começar depois que outra, indicada no campo de relacionamento, for concluída pela mesma equipe ou por outra. |
| **Estimada** | Demanda cuja estimativa de esforço já foi dada e aceita. |
| **Sem dono** | Demanda aberta que ainda não foi atribuída a nenhuma pessoa da equipe e que deve ser distribuída na reunião de segunda-feira. |
| **Em teste** | Demanda cujo resultado está sendo conferido pela equipe antes de seguir para a homologação com o solicitante. |
| **Urgente depois** | Demanda marcada como urgente por engano e que voltou ao nível normal depois da conferência feita pelo responsável. |
| **Aprovada** | Demanda cuja entrega foi aceita pelo solicitante e que aguarda apenas o fechamento. |
| **Reprovada** | Demanda cuja entrega foi recusada, com a justificativa registrada no próprio cadastro para consulta da equipe e do solicitante. |
| **Cobrada** | Demanda que gera cobrança a uma área ou empresa e que deve trazer o centro de custo preenchido. |
| **Gratuita** | Demanda sem cobrança. |
| **Recorrente** | Demanda que se repete todo mês, com os mesmos responsáveis e a mesma descrição, apenas com novas datas. |

2.2. Os rótulos de apoio podem ser combinados com qualquer nível.
