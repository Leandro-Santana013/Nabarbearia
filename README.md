# NA Barbearia

Aplicação de agendamento e gestão da NA Barbearia, em Santos/SP. Reúne o site público, a área do cliente, a operação do barbeiro e o painel do proprietário, integrados a uma API com persistência em SQLite.

## Tecnologias

- **Frontend:** React 19, Vite, TypeScript/JavaScript, Tailwind CSS, componentes shadcn/ui com Base UI, animações Motion e ícones Lucide.
- **Design system:** Plus Jakarta Sans, azul `#0099FF`, superfícies brancas e layout responsivo.
- **Backend:** Rust, Axum e SQLite, com migrações automáticas.
- **Autenticação:** sessão em cookie HttpOnly, proteção CSRF, login com Google (Google Identity Services) e permissões por perfil (`client`, `barber`, `admin`, `super_admin` e `owner`).
- **Mobile (equipe):** Tauri 2 para Android ARM64 com verificação de atualização e notificações locais.

## Funcionalidades

### Site público e Landing Page

- Apresentação institucional da barbearia em Santos/SP, localização, horários e vídeo showreel com mídia otimizada.
- Catálogo público de serviços com seleção de intenção de reserva que encaminha o visitante diretamente ao fluxo de agendamento após login.
- Equipe operacional exibida sem expor contas administrativas.

### Cliente

- Catálogo com pesquisa, categorias, preços e durações.
- Escolha de profissional (ou "qualquer disponível"), consulta de disponibilidade real na API e reserva com proteção contra duplicidade.
- Comprovante recuperável pelo ID do agendamento mesmo após recarregar a página.
- Próximos agendamentos, histórico, cancelamento, remarcação (preservando preço histórico) e avaliação.
- Cadastro/login por e-mail e senha ou conta Google, edição de perfil (nome, e-mail, telefone e senha) e contato com a recepção pelo WhatsApp.

Visitantes podem consultar o catálogo. Reservas e gerenciamento de agendamentos exigem autenticação e são persistidos na API.

### Barbeiro

Navegação inferior com três abas:

- **Agenda:** datas em pílulas, atendimento atual em destaque, próximos horários e histórico recolhido.
- **Meus Ganhos:** serviços concluídos, comissões calculadas e pendências da data selecionada.
- **Perfil:** edição de dados da conta e senha, contato com a recepção e logout.

Principais recursos operacionais:

- Iniciar/concluir atendimentos, registrar falta, cadastrar clientes presenciais (encaixe) e bloquear almoço ou pausas.
- Edição de telefone, observações e pagamento previsto diretamente no card; atalho de WhatsApp para o cliente ou recepção.
- Encaixes e bloqueios respeitam os horários e conflitos da agenda; o estado permanece salvo após recarregar a página.
- **Lembretes locais no Android:** no aplicativo da equipe (a partir da versão `0.2.5`), agenda notificações locais 1 hora antes dos próximos atendimentos.

### Gestão (Administrador, Superadministrador e Proprietário)

Os papéis de gestão se dividem entre **Administrador** (operação de agenda, equipe e serviços) e **Superadministrador / Proprietário** (acesso completo, incluindo indicadores financeiros e repasses):

- **Financeiro:** produção por dia ou mês, taxa de faltas, comissões a pagar, formas de pagamento previstas/recebidas e repasses registrados.
- **Fechamento (Checkout) de atendimento:** registro pela gestão dos serviços efetivamente realizados (com nomes e preços congelados no histórico) e da forma de pagamento efetivamente recebida (`PIX`, dinheiro, débito ou crédito), separada da forma prevista no agendamento.
- **Correção administrativa com auditoria:** edição de atendimentos já concluídos mediante motivo obrigatório, gravada em histórico imutável (*append-only*). Recalcula automaticamente comissões ainda não pagas ou lança ajustes positivos/negativos para o próximo repasse quando a comissão já foi paga.
- **Equipe:** cadastro/edição de profissionais, escalas e regras de comissão por barbeiro e serviço.
- **Agenda Geral:** consulta por data/profissional, remanejamento e cancelamento em lote (até 100 reservas confirmadas e não iniciadas, com rollback completo em caso de conflito).
- **Serviços:** cadastro e edição de preço, duração, categoria e status ativo/inativo.
- **Modo híbrido:** acesso à agenda profissional do próprio gestor, mantendo suas permissões administrativas.

As comissões são calculadas na conclusão sobre o valor registrado no atendimento. Salvar uma regra também regulariza pendências compatíveis, preservando comissões já calculadas. O registro de repasses vincula cada comissão (e eventuais ajustes) ao pagamento registrado e impede duplicidade; ele não realiza transferência bancária.

## Executar localmente

### Requisitos

- Node.js **24 recomendado**, com npm.
- Rust **1.99.1** e Cargo (versão fixada em `rust-toolchain.toml`).
- Ferramentas de compilação C/C++ da plataforma para as dependências nativas do backend.

O SQLite é compilado junto ao backend; não é necessário instalar um servidor de banco separado. Execute os comandos a partir da raiz do repositório.

### 1. Instalar dependências

```bash
git clone https://github.com/Leandro-Santana013/Nabarbearia.git
cd Nabarbearia
npm ci
```

### 2. Iniciar a API

Em um terminal:

```bash
npm run dev:backend
```

O script lê `backend/.env`. Se não houver token de bootstrap configurado, gera um token aleatório e o salva nesse arquivo, ignorado pelo Git. Não é necessário gerar o token manualmente para o desenvolvimento local.

A API escuta, por padrão, em **http://127.0.0.1:3001**. Para verificar:

```bash
curl http://127.0.0.1:3001/api/v1/health
```

Resposta esperada: `{"status":"ok"}`.

### 3. Iniciar o frontend

Em outro terminal:

```bash
npm run dev
```

Abra **http://127.0.0.1:5173**. O Vite encaminha `/api` para o backend na porta 3001. Mantenha os dois terminais em execução.

### Frontend compilado

```bash
npm run build
npm run dev:backend
```

Com o build disponível em `dist/`, o próprio backend serve a aplicação em **http://127.0.0.1:3001**. Encerre uma instância já aberta antes de iniciar outra na mesma porta.

## Android com Tauri: aplicativo online da equipe

O aplicativo Tauri 2 para Android ARM64 abre **https://na-barbearia.duckdns.org/equipe**.
Barbeiros e proprietário entram nessa área; clientes continuam usando o site com
landing page, cadastro e agendamento. Uma sessão válida é restaurada por até sete dias.
O aplicativo exige internet e usa o backend hospedado, sem depender de USB ou do computador ligado.

O [guia de implantação e atualizações](docs/DEPLOY.md) explica Oracle, HTTPS, migração única do banco,
backups privados, recuperação e o workflow **Publicar demonstração** no GitHub Actions, executado automaticamente a cada push para `master` no repositório principal.

São necessários Android SDK/NDK, JDK 21, depuração USB autorizada e Rust com o
alvo `aarch64-linux-android`. No Windows, o script usa o JDK do Android Studio,
o NDK instalado e o toolchain GNU com MinGW/GCC no PATH, sem alterar o toolchain
padrão do backend:

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal --target aarch64-linux-android
npm run android:init
$env:NABARBEARIA_ANDROID_CERT_SHA256 = 'f2c706099c3bbb66fc204751ab962129a885f7e2502075b34c570493c3185d16'
npm run android:build
```

`android:build` exige a assinatura existente e o SHA-256 do certificado aprovado para atualizar o app instalado. O valor acima foi conferido no APK existente em 29/10/2026; uma instalação nova deve usar seu próprio certificado aprovado. A preparação verifica assinatura, pacote e versão embutida com `apksigner`/`aapt`, compara com `tauri.properties` e calcula tamanho/hash sobre o mesmo snapshot do APK.
Somente em uma instalação inteiramente nova, sem assinatura anterior a preservar,
use `npm run android:signing` para criar a chave.
Guarde um backup privado destes dois arquivos, necessários para futuras
atualizações com a mesma assinatura:

- `src-tauri/gen/android/nabarbearia-release.p12`
- `src-tauri/gen/android/keystore.properties`

Ambos são ignorados pelo Git. O Gradle usa essa chave para assinar a versão
release; `android:build:debug` gera a variante de desenvolvimento separada.
O APK de release fica em `src-tauri/gen/android/app/build/outputs/apk/`.

### Atualizações do aplicativo da equipe

O app verifica a versão Android antes de mostrar login ou painel e ao retornar do segundo plano.
Se houver uma versão mais nova, a tela **Atualize para continuar** bloqueia o painel e oferece
**Atualizar aplicativo**. Se a sessão expirou, o login da equipe é solicitado nessa etapa.
O download usa a sessão existente; o Android solicita autorização de instalação e confirmação.
Cancelar a instalação mantém a tela de atualização. Navegadores comuns não recebem esse bloqueio.

`npm run android:build` gera `artifacts/NA-Barbearia-arm64-release.apk` e `artifacts/release.json`
com versão, tamanho e SHA-256. Aumente `version` em `src-tauri/tauri.conf.json` e
`src-tauri/Cargo.toml` a cada atualização nativa e preserve a chave de assinatura.
Web/backend e Android têm entregas independentes. O pacote web contém `backend`, `dist`, `REVISION` e `DELIVERY.json`, com inventário de hashes e protocolo do helper. A publicação automática após push para `master` no repositório principal executa os testes e verifica a compatibilidade do helper instalado antes de enviar o pacote. Também é possível executar manualmente e gerar somente o pacote. O usuário de deploy continua sem permissão para substituir código privilegiado ou instalar Android.

Um administrador pode instalar o par Android aprovado com `sudo /usr/local/sbin/nabarbearia install-android /caminho/preparado`. O comando valida tamanho/hash antes da troca, mantém cópia privada anterior, disponibiliza APK antes do manifesto e recupera o par se o anúncio falhar. Consulte [o contrato e os estágios de entrega](docs/RELEASE-VALIDATION.md).

`GET /api/v1/staff/android/release` disponibiliza somente informações da versão, sem cache;
sem manifesto, retorna 204 (nenhum APK anunciado). Manifesto presente com APK ausente, tamanho/hash divergente ou dados inválidos falha sem anunciar uma atualização. O APK continua restrito a barbeiros e proprietário em
`GET /api/v1/staff/android/apk`. Uma falha na consulta oferece **Tentar novamente**.
Apps antigos sem identificação de versão são reconhecidos pelo Android WebView e recebem
a orientação para abrir o arquivo pela notificação de download nesta primeira atualização.
É preciso instalar uma vez o APK 0.2.2 ou posterior para habilitar a abertura do instalador
pelo próprio app. Este fluxo é destinado à distribuição direta do APK; uma publicação na
Google Play deve usar o mecanismo de atualização da loja.

Para instalar a atualização por USB, opcionalmente use:

```powershell
adb devices
adb -d install -r artifacts/NA-Barbearia-arm64-release.apk
adb -d shell am start -n br.com.nabarbearia.app/.MainActivity
```

O arquivo em `artifacts/` é a cópia de entrega da build assinada. Após instalar,
o cabo pode ser desconectado. A equipe também pode entrar pelo navegador em
`/equipe/download` e baixar o APK autenticado. Alterações nas telas e no backend
chegam pela publicação no servidor; alterações nativas exigem outro APK com versão superior.

## Rotas e acesso

| Perfil | Rota | Conteúdo |
| --- | --- | --- |
| Público | `/` | Apresentação da barbearia e localização |
| Público | `/login`, `/entrar`, `/cadastro` | Autenticação e cadastro de cliente |
| Equipe | `/equipe`, `/equipe/login` | Login exclusivo de barbeiro/proprietário e restauração de sessão |
| Equipe | `/equipe/barbeiro`, `/equipe/gestao/...` | Painéis dentro do aplicativo |
| Equipe | `/equipe/download` | Download autenticado do APK |
| Cliente | `/home` | Catálogo de serviços |
| Cliente | `/servico`, `/detalhes` | Seleção de profissional |
| Cliente | `/horarios` | Seleção de data e horário |
| Cliente | `/confirmacao?id=...` | Comprovante da reserva salva |
| Cliente | `/meus-agendamentos`, `/perfil` | Agendamentos e conta |
| Barbeiro | `/barbeiro` | Agenda, ganhos e perfil |
| Proprietário | `/gestao/financeiro` | Indicadores financeiros |
| Proprietário | `/gestao/barbeiros` | Equipe, escalas, comissões e repasses |
| Proprietário | `/gestao/agenda-geral` | Agenda de toda a equipe |
| Proprietário | `/gestao/servicos` | Catálogo e preços |
| Proprietário | `/gestao/minha-agenda` | Agenda no modo híbrido |
| Desenvolvimento | `/styleguide` | Referência visual dos componentes |

`/painel` e `/agendar` direcionam a conta autenticada ao módulo correspondente: cliente → Home, barbeiro → agenda e proprietário → gestão. O acesso direto às áreas protegidas também verifica a sessão e as permissões.

Não há credenciais universais de acesso. Para o banco de demonstração existente, solicite uma conta à equipe responsável. Em um banco novo, o primeiro proprietário deve ser criado pelo endpoint de configuração; consulte o [README do backend](backend/README.md#primeiro-proprietário).

## Dados e configuração

- `src/data/barbershopData.ts`: catálogo local, profissionais e informações institucionais fornecidas para o projeto.
- `src/services/api.ts`: comunicação entre a interface e a API.
- `backend/data/`: banco SQLite local; o snapshot já versionado é destinado à demonstração.
- `backend/migrations/`: estrutura do banco e atualizações aplicadas na inicialização.
- `backend/.env.example`: referência das variáveis de ambiente.

Nos fluxos integrados, serviços, profissionais, disponibilidade, agendamentos e comissões vêm da API. Os dados locais não substituem os cadastros persistidos no backend.

Para receber reservas, cadastre serviços ativos, profissionais ativos e suas escalas no painel de gestão. Ao ativar o modo híbrido, configure também a escala do gestor.

## Testes e verificações

```bash
npm test
npm run test:release
npm run build
cargo fmt --manifest-path backend/Cargo.toml --check
cargo test --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml -- -D warnings
git diff --check
```

Para os fluxos completos no navegador:

```bash
npm run test:client-flow
npm run test:owner-flow
npm run test:staff-flow
npm run test:access-flow
npm run test:account-flow
npm run test:booking-flow
npm run test:landing-intent-flow
npm run test:barber-responsive
npm run test:android-update-flow
npm run test:android-startup-flow
```

- **Cliente/barbeiro:** login, reserva, comprovante, remarcação, avaliação, cancelamento, encaixe, observações, início/conclusão, falta, pausas e navegação entre abas.
- **Proprietário/gestão:** serviços ativos/inativos, edição de equipe, escalas, comissões, repasses, fechamento/correção de atendimentos, remanejamento/cancelamento em lote, rollback de conflitos e modo híbrido.
- **Acesso:** entradas antigas de cliente/barbeiro/proprietário, permissões, voltar/avançar e expiração real por HTTP 401 nas entradas pública e da equipe.
- **Conta:** cliente e barbeiro editam nome, e-mail, telefone e senha; cancelamento, erros recuperáveis, persistência, novo login e comissão protegida, com formulários em 320/390/1440 px e ampliação de 200%.
- **Reserva:** retorno da autenticação, domingo permitido pela escala com navegador em outro fuso, profissional concreto para “qualquer disponível”, clique repetido, resposta perdida depois da gravação, repetição com a mesma chave, comprovante após recarga, preço histórico na remarcação e recuperação de conflito.
- **Landing, responsividade e Android:** intenção de reserva a partir da landing page, layout responsivo da agenda do barbeiro, inicialização e bloqueio de atualização do app Android.

Os testes de navegador requerem Google Chrome/Chromium e Rust. A variável `CHROME_BIN` permite indicar outro executável compatível. Eles iniciam uma API e um banco temporários nas portas **3011** e **9224**, sem alterar o banco local da barbearia. Execute um fluxo por vez.

A infraestrutura comum fica em `scripts/test-support/flow-test.mjs`. Os cenários mantêm suas ações e asserções de negócio; o suporte cuida de processos, banco temporário, CDP, diagnóstico e limpeza. Portas ocupadas são recusadas, sem encerrar a execução que as utiliza. Em caso de falha, o log informa etapa, causa e diretório temporário de evidências, com captura quando possível e credenciais redigidas.

Para verificar o suporte: `npm run test:flow-support`, após o build. Com `NABARBEARIA_TEST_BACKEND` apontando para o backend compilado, também é executado o teste de recuperação após falha do Chrome; sem essa variável, somente esse caso é ignorado. O workflow executa todos os casos após compilar o backend. Essa variável também permite reutilizar um executável nos fluxos em vez de iniciar por `cargo run`.

A coordenação de acesso fica em `src/lib/access/`: `session.ts` concentra restauração, expiração, logout e respostas atrasadas; `AccessProvider` integra essa coordenação ao React e à retomada do app; `routing.ts` define os destinos por perfil/canal. Os dashboards recebem a sessão controlada. O serviço HTTP mantém cookies/CSRF e uma assinatura de expiração, sem consultar URLs de tela. `/painel` e `/agendar` preservam compatibilidade encaminhando aos painéis atuais; perfil desconhecido recebe acesso negado. A entrada `/equipe` continua dentro do bloqueio de atualização Android.

O calendário usado na reserva fica em `src/lib/shop-calendar.ts`. O módulo `src/lib/booking/` concentra intenção de reserva/remarcação, valores reais em centavos, seleção de profissional, chave de repetição, disponibilidade e falhas de confirmação. A tela real permite consultar todos os dias do período; a API decide se a escala permite reservar. A demonstração mantém os horários institucionais. Uma falha de conexão na confirmação preserva a seleção para repetir a mesma intenção; um conflito confirmado atualiza os horários.

## Limites atuais e pretensões de implementação

### Limites das integrações atuais

- **WhatsApp:** os links abrem o contato diretamente no aplicativo; ainda não há envio automático de comprovantes ou lembretes.
- **Perfil e segurança:** cliente e barbeiro podem editar nome, e-mail, telefone e senha no próprio perfil (alterações de e-mail e senha exigem a senha atual e encerram outras sessões). A comissão continua sob controle exclusivo da gestão.
- **Recuperação de senha:** depende de serviço próprio de envio de e-mail/SMS; a interface não simula sucesso dessa operação.
- **Financeiro:** o faturamento reflete serviços concluídos e fechamentos registrados, mas o lucro líquido não é apurado por ausência de controle de despesas e impostos. O registro de repasses não executa transferência bancária.

### Pretensões de implementação (Roadmap)

- **Recuperação de senha:** fluxo completo de redefinição via e-mail/token temporário com expiração.
- **Notificações e automação de WhatsApp:** envio automático de comprovantes de reserva, confirmações e lembretes de horário para clientes.
- **Gestão financeira ampliada:** lançamento de despesas fixas/variáveis e impostos para apuração de lucro líquido e fluxo de caixa completo.

## Problemas comuns

| Sintoma | Como resolver |
| --- | --- |
| `Address already in use` / `AddrInUse` ao iniciar a API | A porta 3001 já está ocupada. Verifique o endpoint de saúde; se a API responder, ela já está em execução. Para reiniciar, use `Ctrl+C` no terminal da instância atual e execute novamente `npm run dev:backend`. |
| Frontend abre, mas não carrega os dados | Confirme que a API responde em `http://127.0.0.1:3001/api/v1/health` e que o frontend foi aberto pela URL permitida na configuração. |
| Nenhum horário disponível | Verifique serviço/profissional ativos, escala cadastrada, pausas e reservas existentes. |
| Comissão pendente | Cadastre a regra do profissional/serviço na aba Equipe. Não há percentual padrão presumido. |
| `cargo` não encontrado | Instale o Rust e reabra o terminal para carregar o PATH. |

## Segurança e colaboração

Sessões usam cookies HttpOnly, CSRF e validação de Origin. O backend aplica permissões por negócio e perfil e usa transações para proteger reservas, comissões e repasses.

Não versione tokens, senhas, arquivos `.env` reais ou arquivos temporários `*.db-wal`/`*.db-shm`. O banco local em uso não faz parte da atualização de código preparada nesta branch. Para produção, configure HTTPS, cookies seguros, origens permitidas e backups conforme a [documentação do backend](backend/README.md).
