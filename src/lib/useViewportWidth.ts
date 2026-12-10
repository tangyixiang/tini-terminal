import { useEffect, useState } from 'react';

function readWidth(): number {
  return typeof window !== 'undefined' && window.innerWidth > 0 ? window.innerWidth : 1280;
}

function readHeight(): number {
  return typeof window !== 'undefined' && window.innerHeight > 0 ? window.innerHeight : 800;
}

/** 跟随窗口宽度变化，用于在渲染时把面板宽度收敛到当前视口可容纳的范围 */
export function useViewportWidth(): number {
  const [width, setWidth] = useState(readWidth);

  useEffect(() => {
    let rafId: number | null = null;
    const handleResize = () => {
      if (rafId !== null) return;
      rafId = requestAnimationFrame(() => {
        rafId = null;
        setWidth(readWidth());
      });
    };

    window.addEventListener('resize', handleResize);
    return () => {
      if (rafId !== null) cancelAnimationFrame(rafId);
      window.removeEventListener('resize', handleResize);
    };
  }, []);

  return width;
}

/** 跟随窗口高度变化，用于在渲染时把底部停靠面板高度收敛到当前视口可容纳的范围 */
export function useViewportHeight(): number {
  const [height, setHeight] = useState(readHeight);

  useEffect(() => {
    let rafId: number | null = null;
    const handleResize = () => {
      if (rafId !== null) return;
      rafId = requestAnimationFrame(() => {
        rafId = null;
        setHeight(readHeight());
      });
    };

    window.addEventListener('resize', handleResize);
    return () => {
      if (rafId !== null) cancelAnimationFrame(rafId);
      window.removeEventListener('resize', handleResize);
    };
  }, []);

  return height;
}
