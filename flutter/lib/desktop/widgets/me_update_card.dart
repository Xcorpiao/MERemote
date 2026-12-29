import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_hbb/utils/multi_window_manager.dart';

/// Independent ME update UI. Automatic checks are read-only.
class MeUpdateCard extends StatefulWidget {
  const MeUpdateCard({super.key});

  @override
  State<MeUpdateCard> createState() => _MeUpdateCardState();
}

class _MeUpdateCardState extends State<MeUpdateCard> {
  static const _lastCheck = 'me-update-last-success';
  static const _interval = Duration(hours: 24);
  Timer? _timer;
  bool _busy = false;
  String _status = '';
  Map<String, dynamic>? _available;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(minutes: 10), (_) => _automatic());
    WidgetsBinding.instance.addPostFrameCallback((_) => _automatic());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  Future<bool> _idle() async {
    // Conservatively defer if any remote subwindow exists, even if hidden.
    if (gFFI.serverModel.clients.any((c) => !c.disconnected)) return false;
    return (await rustDeskWinManager.getAllSubWindowIds()).isEmpty;
  }

  Future<void> _automatic() async {
    if (!mounted || _busy || _available != null) return;
    final previous = int.tryParse(bind.mainGetLocalOption(key: _lastCheck));
    final now = DateTime.now().millisecondsSinceEpoch;
    if (previous != null && now >= previous && now - previous < _interval.inMilliseconds) return;
    await _check(false);
  }

  Future<Map<String, dynamic>> _request(String key) async {
    final value = await bind.mainGetCommon(key: key);
    return Map<String, dynamic>.from(jsonDecode(value) as Map);
  }

  Future<void> _check(bool manual) async {
    if (_busy || !mounted) return;
    setState(() {
      _busy = true;
      if (manual) _status = 'Consultando atualizações...';
    });
    try {
      if (!await _idle()) {
        if (manual && mounted) setState(() => _status = 'Aguarde o fim do atendimento.');
        return;
      }
      final result = await _request('me-update-check');
      if (!mounted) return;
      if (result['status'] == 'current' || result['status'] == 'available') {
        bind.mainSetLocalOption(key: _lastCheck, value: DateTime.now().millisecondsSinceEpoch.toString());
      }
      setState(() {
        if (result['status'] == 'available') {
          _available = result;
          _status = '';
        } else if (result['status'] == 'current') {
          _available = null;
          _status = manual ? 'Você já está na versão mais recente.' : '';
        } else if (manual) {
          _status = 'Não foi possível verificar: ${result['message'] ?? 'erro desconhecido'}';
        }
      });
    } catch (e) {
      if (manual && mounted) setState(() => _status = 'Não foi possível consultar atualizações.');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _apply() async {
    final available = _available;
    if (_busy || available == null || !mounted) return;
    setState(() {
      _busy = true;
      _status = 'Verificando sessões e baixando pacote assinado...';
    });
    try {
      if (!await _idle()) {
        if (mounted) setState(() => _status = 'Aguarde o fim do atendimento.');
        return;
      }
      final result = await _request('me-update-apply:${jsonEncode([available['version'], available['format']])}');
      if (!mounted) return;
      if (result['status'] == 'portable') {
        final path = result['path'] as String;
        setState(() {
          _available = null;
          _status = 'Nova versão portátil verificada. Feche o ME Remote e abra o novo arquivo.\n$path';
        });
        await Process.start('explorer.exe', ['/select,', path]);
      } else if (result['status'] == 'installed') {
        setState(() {
          _available = null;
          _status = 'Instalador iniciado. Siga as instruções do Windows.';
        });
      } else {
        setState(() => _status = 'Atualização não concluída: ${result['message'] ?? 'erro desconhecido'}');
      }
    } catch (_) {
      if (mounted) setState(() => _status = 'Atualização não concluída. A versão atual foi mantida.');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final update = _available;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const Text('ME Update • v0.7.0',
              style: TextStyle(color: Color(0xFF19668B), fontWeight: FontWeight.bold)),
          TextButton(
            onPressed: _busy ? null : () => _check(true),
            child: const Text('Buscar atualizações'),
          ),
          if (_busy) const LinearProgressIndicator(),
          if (update != null) ...[
            Text('Nova versão: ${update['version']}',
                style: const TextStyle(fontWeight: FontWeight.bold)),
            Text('${update['notes'] ?? ''}', maxLines: 8, overflow: TextOverflow.ellipsis),
            ElevatedButton(
              onPressed: _busy ? null : _apply,
              child: Text(update['format'] == 'msi' ? 'Atualizar agora' : 'Baixar nova versão portátil'),
            ),
            TextButton(
              onPressed: _busy ? null : () => setState(() {
                _available = null;
                _status = '';
              }),
              child: const Text('Lembrar depois'),
            ),
          ],
          if (_status.isNotEmpty) Text(_status, style: const TextStyle(fontSize: 11)),
        ],
      ),
    );
  }
}
