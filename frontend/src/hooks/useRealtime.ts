"use client";

import { useEffect, useState } from "react";
import { WS_URL } from "@/lib/api";

export interface RealtimePacket {
  type: string;
  payload?: Record<string, any>;
}

export function useRealtime(onEvent?: (pkt: RealtimePacket) => void) {
  const [connected, setConnected] = useState(false);
  const [events, setEvents] = useState<RealtimePacket[]>([]);

  useEffect(() => {
    let ws: WebSocket | null = null;
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | null = null;

    const connect = () => {
      if (!alive) return;
      try {
        ws = new WebSocket(WS_URL);
        ws.onopen = () => {
          if (alive) setConnected(true);
        };
        ws.onclose = () => {
          if (alive) {
            setConnected(false);
            timer = setTimeout(connect, 4000);
          }
        };
        ws.onerror = () => {
          ws?.close();
        };
        ws.onmessage = (msg) => {
          try {
            const parsed = JSON.parse(msg.data) as RealtimePacket;
            setEvents((prev) => [parsed, ...prev].slice(0, 12));
            onEvent?.(parsed);
          } catch {
            // ignore non-json frames
          }
        };
      } catch {
        timer = setTimeout(connect, 5000);
      }
    };

    connect();
    return () => {
      alive = false;
      if (timer) clearTimeout(timer);
      ws?.close();
    };
  }, [onEvent]);

  return { connected, events };
}
