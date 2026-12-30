const PROXIMITY_SELECTOR =
  '.card, .hero-strip, .btn-power, .style-card, .theme-switch, .stat-chip, .btn, .nav-item, .server-select-trigger';
const PROXIMITY_RADIUS = 220;

export function attachProximityEffect(): () => void {
  let rafId = 0;
  let lastX = -9999;
  let lastY = -9999;

  const clearAll = () => {
    const active = document.querySelectorAll<HTMLElement>('[data-prox-active]');
    active.forEach((el) => {
      el.style.setProperty('--prox', '0');
      el.removeAttribute('data-prox-active');
    });
  };

  const update = () => {
    rafId = 0;
    const x = lastX;
    const y = lastY;
    const elements = document.querySelectorAll<HTMLElement>(PROXIMITY_SELECTOR);
    const vh = window.innerHeight;
    const vw = window.innerWidth;

    for (let i = 0; i < elements.length; i++) {
      const el = elements[i];
      const rect = el.getBoundingClientRect();

      // Skip off-screen or collapsed elements
      if (
        rect.width === 0 ||
        rect.height === 0 ||
        rect.bottom < -PROXIMITY_RADIUS ||
        rect.top > vh + PROXIMITY_RADIUS ||
        rect.right < -PROXIMITY_RADIUS ||
        rect.left > vw + PROXIMITY_RADIUS
      ) {
        if (el.hasAttribute('data-prox-active')) {
          el.style.setProperty('--prox', '0');
          el.removeAttribute('data-prox-active');
        }
        continue;
      }

      const dx = Math.max(rect.left - x, 0, x - rect.right);
      const dy = Math.max(rect.top - y, 0, y - rect.bottom);
      const dist = Math.hypot(dx, dy);

      if (dist < PROXIMITY_RADIUS) {
        const prox = (1 - dist / PROXIMITY_RADIUS).toFixed(3);
        el.style.setProperty('--mx', `${(x - rect.left).toFixed(1)}px`);
        el.style.setProperty('--my', `${(y - rect.top).toFixed(1)}px`);
        el.style.setProperty('--prox', prox);
        el.setAttribute('data-prox-active', '1');
      } else if (el.hasAttribute('data-prox-active')) {
        el.style.setProperty('--prox', '0');
        el.removeAttribute('data-prox-active');
      }
    }
  };

  const onPointerMove = (e: PointerEvent) => {
    lastX = e.clientX;
    lastY = e.clientY;
    if (!rafId) {
      rafId = window.requestAnimationFrame(update);
    }
  };

  const onPointerLeave = () => {
    lastX = -9999;
    lastY = -9999;
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
    clearAll();
  };

  window.addEventListener('pointermove', onPointerMove, { passive: true });
  document.documentElement.addEventListener('pointerleave', onPointerLeave);

  return () => {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
    window.removeEventListener('pointermove', onPointerMove);
    document.documentElement.removeEventListener('pointerleave', onPointerLeave);
    clearAll();
  };
}
