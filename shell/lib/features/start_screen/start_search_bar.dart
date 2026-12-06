import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Clean centered top search input for the Full-Screen Start Screen.
class StartSearchBar extends ConsumerStatefulWidget {
  const StartSearchBar({
    required this.onSubmit,
    super.key,
  });

  final VoidCallback onSubmit;

  @override
  ConsumerState<StartSearchBar> createState() => _StartSearchBarState();
}

class _StartSearchBarState extends ConsumerState<StartSearchBar> {
  late final TextEditingController _controller;
  late final FocusNode _focusNode;
  bool _focused = false;

  @override
  void initState() {
    super.initState();
    final initial = ref.read(shellUiStateProvider).startSearchQuery;
    _controller = TextEditingController(text: initial);
    _focusNode = FocusNode()
      ..addListener(() {
        if (mounted) {
          setState(() => _focused = _focusNode.hasFocus);
        }
      });
  }

  @override
  void dispose() {
    _controller.dispose();
    _focusNode.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final query = ref.watch(shellUiStateProvider.select((s) => s.startSearchQuery));
    if (_controller.text != query) {
      _controller.value = TextEditingValue(
        text: query,
        selection: TextSelection.collapsed(offset: query.length),
      );
    }

    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 480),
        child: AnimatedContainer(
          duration: AnjuMotion.fast,
          curve: AnjuMotion.decelerate,
          height: 40,
          decoration: BoxDecoration(
            color: tokens.surfaceElevated,
            borderRadius: BorderRadius.circular(6),
            border: Border.all(
              color: _focused ? tokens.borderFocused : tokens.borderHairline,
            ),
          ),
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: Row(
            children: <Widget>[
              Icon(
                Icons.search_rounded,
                size: 17,
                color: _focused ? tokens.accent : tokens.textMuted,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: TextField(
                  key: const ValueKey<String>('start-search-input'),
                  controller: _controller,
                  focusNode: _focusNode,
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: tokens.textPrimary,
                      ),
                  cursorColor: tokens.accent,
                  decoration: InputDecoration(
                    isDense: true,
                    border: InputBorder.none,
                    hintText: 'Search applications...',
                    hintStyle: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          color: tokens.textMuted,
                        ),
                  ),
                  onChanged: (value) {
                    ref.read(shellUiStateProvider.notifier).setStartSearchQuery(value);
                  },
                  onSubmitted: (_) => widget.onSubmit(),
                ),
              ),
              if (query.isNotEmpty)
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () {
                    ref.read(shellUiStateProvider.notifier).setStartSearchQuery('');
                  },
                  child: Padding(
                    padding: const EdgeInsets.all(4),
                    child: Icon(
                      Icons.close_rounded,
                      size: 15,
                      color: tokens.textMuted,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
