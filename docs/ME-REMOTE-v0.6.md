# ME Remote v0.6 — política de suporte

Base v0.5 validada: 14/14 testes em 14/12/2026, branch me-remote-v0.5-validada.

Windows: negar câmera, terminal, túnel TCP/RDP, áudio e impressão nas verificações de permissões do servidor, inclusive antes de permissões fornecidas pelo servidor de controle. Bloquear tipos de conexão de saída diferentes de acesso remoto e transferência de arquivos no ponto Client::start. Rejeitar solicitações de voz e formatos/quadros de áudio recebidos no servidor; impedir ativação de áudio via IPC. Omitir cartão de atualização padrão na tela inicial; não é desativação completa do atualizador. A política não constitui auditoria: revisar outros pontos de entrada, áudio/impressão do lado cliente, instalador de driver, menus, atualizações manuais e conexões com clientes convencionais. Testar regressões e tentativas negadas em ambiente controlado antes de produção.

## Revisão 2
Terminal e impressão retornam às permissões originais, sem forçar autorização; terminal volta ao menu principal. Flutter: disponibilizar fallback unzip via tar e verificar SDK antes de compilar. Áudio/câmera/túnel permanecem restringidos. Testes pendentes.
