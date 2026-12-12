import { useEffect, useRef } from 'react';
import { PerspectiveCamera, Scene } from 'three';
import { CSS3DObject, CSS3DRenderer } from 'three/examples/jsm/renderers/CSS3DRenderer.js';

const repeat = (count: number, segment: string) => Array.from({ length: count }, (_, i) =>
  `<g transform="rotate(${i * 360 / count})">${segment}</g>`).join('');
const engravings = [
  '<circle r="480"/><circle r="472"/><circle r="444"/><circle r="439"/>' +
    repeat(180, '<path d="M0-470v10"/>') + repeat(36, '<path d="M0-472v28"/>') +
    repeat(12, '<path fill="#d7ae66" d="M0-494l7 14-7 14-7-14z"/><circle cy="-480" r="13"/>'),
  '<circle r="420"/><circle r="395"/><circle r="370"/>' +
    repeat(24, '<path d="M0-420 50-373 100-405 M0-414 50-367 100-399"/><circle cy="-410" r="4"/>') +
    repeat(8, '<path d="M0-366 258 258-366 0Z"/>'),
  '<circle r="330"/><circle r="313"/><circle r="190"/><circle r="181"/>' +
    repeat(12, '<circle cy="-324" r="11"/><circle cy="-324" r="4" fill="#fff1a9"/><path d="M0-313 22-180 0-66-22-180Z"/>') +
    repeat(60, '<path d="M0-310v12"/>') + '<circle r="66"/><circle r="40"/>',
];

// Transparent vector dials stay sharp at phone DPI without a WebGL context.
export default function Astrolabe() {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = host.current!;
    const scene = new Scene();
    const camera = new PerspectiveCamera(35, 1, 1, 3000);
    const renderer = new CSS3DRenderer();
    node.append(renderer.domElement);
    const rings = engravings.map((drawing, i) => {
      const plane = document.createElement('div');
      plane.innerHTML = `<svg width="1000" height="1000" viewBox="-500 -500 1000 1000" fill="none" stroke="currentColor" stroke-width="1.4">${drawing}</svg>`;
      const ring = new CSS3DObject(plane);
      plane.style.pointerEvents = 'none';
      ring.position.z = i * 24;
      scene.add(ring);
      return ring;
    });
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    let frame = 0, last = -100, x = 0, y = 0;
    function draw(time: number) {
      if (!reduced.matches) frame = requestAnimationFrame(draw);
      if (time - last < 40) return;
      last = time;
      rings.forEach((ring, i) => {
        ring.rotation.x = -.27 + (i - 1) * .19 + y * .13;
        ring.rotation.y = (i - 1) * .21 + x * .19;
        ring.rotation.z = (i === 1 ? -1 : 1) * time * .000035 * (i + 1);
      });
      renderer.render(scene, camera);
    }
    const resize = () => {
      const { clientWidth: w, clientHeight: h } = node;
      if (!w || !h) return;
      renderer.setSize(w, h);
      camera.aspect = w / h;
      camera.position.z = 1550 * h / Math.max(h * 1.48, w * .93);
      camera.updateProjectionMatrix();
      cancelAnimationFrame(frame);
      last = -100;
      draw(reduced.matches ? 0 : performance.now());
    };
    const move = (event: PointerEvent) => {
      x = event.clientX / innerWidth - .5; y = event.clientY / innerHeight - .5;
    };
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    window.addEventListener('pointermove', move);
    reduced.addEventListener('change', resize);
    return () => {
      observer.disconnect(); cancelAnimationFrame(frame);
      window.removeEventListener('pointermove', move);
      reduced.removeEventListener('change', resize);
      renderer.domElement.remove();
    };
  }, []);
  return <div className="veil-astrolabe" aria-hidden="true" ref={host} />;
}
