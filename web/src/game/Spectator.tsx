import { useEffect, useState } from 'react';
import { ApiError, getCatalog, pollState } from './api';
import { RoomLobby, Table } from './Table';
import type { Catalog, View } from './types';

export function Spectator({ roomId, inviteCode }: { roomId: string; inviteCode: string }) {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [view, setView] = useState<View | null>(null);
  const [team, setTeam] = useState(0);
  const [error, setError] = useState('');
  useEffect(() => {
    if (!roomId || !inviteCode) { setError('观战链接缺少房间号或邀请码。'); return; }
    const controller = new AbortController();
    const { signal } = controller;
    let version: number | undefined;
    let timer: ReturnType<typeof setTimeout>;
    let polling = false;
    let stopped = false;
    const schedule = () => { timer = setTimeout(sync, document.hidden ? 10000 : 1500); };
    async function sync() {
      if (polling || stopped) return;
      polling = true;
      try {
        const next = await pollState({ roomId, inviteCode }, version, signal);
        if (signal.aborted) return;
        if (next) { setView(next); version = next.version; }
        setError('');
      } catch (e) {
        if (signal.aborted) return;
        stopped = e instanceof ApiError && e.status >= 400 && e.status < 500;
        setError(stopped ? (e as ApiError).message : '连接中断，正在重试…');
      } finally { polling = false; }
      if (!stopped) schedule();
    }
    const visibility = () => {
      if (polling || stopped) return;
      clearTimeout(timer);
      if (document.hidden) schedule();
      else void sync();
    };
    document.addEventListener('visibilitychange', visibility);
    void getCatalog(signal).then(setCatalog).catch(() => { /* Public cards remain readable in the view. */ });
    void sync();
    return () => { controller.abort(); clearTimeout(timer); document.removeEventListener('visibilitychange', visibility); };
  }, [roomId, inviteCode]);

  const playing = view && view.status !== 'lobby';
  return <div className={playing ? 'hg-app hg-at-table' : 'hg-app'}>
    <header className="hg-header"><strong className="hg-brand">观战中</strong>
      <nav>{view?.pause && <span>已暂停</span>}
        {playing && <button className="hg-nav-button" onClick={() => setTeam(1 - team)}>翻转视角 · 团队 {team + 1} 在下</button>}
        <a className="hg-nav-button" href="/">退出观战</a>
      </nav>
    </header>
    {error && <div role="alert" className="hg-error">{error}</div>}
    {view && (playing
      ? <Table view={view} catalog={catalog} spectatorTeam={team} connection={error ? 'offline' : 'online'} busy={false} onAction={() => {}} />
      : <RoomLobby view={view} catalog={catalog} busy onAction={() => {}} />)}
  </div>;
}
