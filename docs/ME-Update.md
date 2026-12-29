# ME Update — v0.7.0 (teste)

O cliente Windows consulta apenas a última release estável de Xcorpiao/MERemote. O canal RustDesk original de atualização está desativado no Windows; rendezvous/relay e demais funcionalidades continuam como na v0.6.

## Preparação da chave da ME (uma vez, em máquina controlada pelo responsável)
Use Python 3.11+ com o pacote cryptography. Em uma pasta privada fora do repositório:

    python res/update/me_sign_release.py generate CAMINHO_PRIVADO/me-update-private.pem

Proteja o PEM com permissões do sistema e backup offline. Nunca envie o arquivo para GitHub, chat ou CI. Copie somente a chave pública hexadecimal exibida para Settings > Secrets and variables > Actions > Variables, nome ME_UPDATE_PUBLIC_KEY. A compilação incorpora essa chave. Sem chave, o programa rejeita toda atualização nova. Não distribua a compilação sem chave como versão de produção.

## Processo de distribuição
1. Atualize VERSION no módulo ME e a versão exibida no widget; ajuste nomes dos binários e aumente a versão MSI monotonamente. A versão do motor RustDesk fica separada.
2. Compile e valide os dois binários MSI e EXE da branch de desenvolvimento. Nunca publique um artefato de teste.
3. Em uma máquina confiável, reúna os dois binários com os nomes ME-Remote-v0.8.0-x86_64.msi e .exe (exemplo) e um arquivo de notas UTF-8.
4. Assine offline: python res/update/me_sign_release.py sign CAMINHO_PRIVADO/me-update-private.pem 0.8.0 notas.txt PASTA_BINARIOS
5. Somente após aprovação, crie uma release com tag v0.8.0, com os dois instaladores, me-update.json e me-update.json.sig. Marque como estável, não prerelease. Não modifique arquivos depois de assinar.

A assinatura Ed25519 cobre a versão, as notas, os nomes, tamanhos e SHA-256 dos arquivos. O cliente rejeita versões anteriores, tags inválidas, artefatos ausentes, conteúdo modificado ou chaves desconhecidas. A assinatura do manifesto não substitui Authenticode do Windows.

## Testes manuais
- Verificar busca manual sem release e persistência de 24h após consulta bem-sucedida. Falhas são tentadas depois de 10 minutos.
- Mostrar versão nova somente com manifesto assinado; testar assinatura adulterada e arquivo com hash incorreto em ambiente isolado.
- Durante sessão recebida ou janela de conexão aberta, não permitir instalação. Verifica novamente a atividade depois do download. Há uma pequena janela de corrida antes do início do instalador; teste esse cenário antes de produção.
- MSI: atualização interativa por mecanismo protegido existente; confirmar upgrade v0.6 para v0.7 e futura atualização, ID, senha, configurações, impressão e terminal.
- Portátil: oferecer download assinado em pasta de staging, abrir a pasta e instruir fechamento da versão anterior antes de iniciar a nova. Não sobrescreve EXE antigo, não troca automaticamente atalhos.
- Revalidar todos os 14 itens da v0.6. Não há rollback automático próprio para portátil; o arquivo anterior permanece disponível. A recuperação MSI usa o comportamento do instalador Windows; não é garantia de rollback completo.
- O fluxo de teste não publica GitHub Releases. Sem chave configurada e release de teste assinada, o caminho de atualização ponta a ponta não pode ser validado.
