export function tabKeydown(e: KeyboardEvent, index: number, count: number, select: (i: number) => void) {
  const map: Record<string, number> = {
    ArrowRight: index + 1,
    ArrowLeft: index - 1,
    Home: 0,
    End: count - 1,
  };
  const target = map[e.key];
  if (target === undefined) return;
  e.preventDefault();
  const next = (target + count) % count;
  select(next);
  const list = (e.currentTarget as HTMLElement).parentElement;
  const buttons = list?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
  buttons?.[next]?.focus();
}
