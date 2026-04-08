const { listen } = window.__TAURI__.event;

// Exponential Moving Average smoothing factor (0 = no change, 1 = instant)
const ALPHA = 0.3;

let smoothDv = 0;
let smoothUv = 0;

function ema(prev, next) {
  // Dampen sudden large drops to avoid 0 KB/s flashes
  if (next < prev * 0.1 && prev > 10) {
    next = prev * 0.4;
  }
  return ALPHA * next + (1 - ALPHA) * prev;
}

function formatSpeed(kbps) {
  return { value: kbps.toFixed(1), unit: 'KB/s' };
}

window.addEventListener("DOMContentLoaded", async () => {
  console.log("DOM loaded, setting up Tauri listener...");
  
  await listen('speed-update', (event) => {
    const { dv, uv } = event.payload;
    
    smoothDv = ema(smoothDv, dv);
    smoothUv = ema(smoothUv, uv);

    const d = formatSpeed(smoothDv);
    const u = formatSpeed(smoothUv);

    document.getElementById('dV').textContent = d.value;
    document.getElementById('dUnit').textContent = d.unit;
    document.getElementById('uV').textContent = u.value;
    document.getElementById('uUnit').textContent = u.unit;
  });
});
