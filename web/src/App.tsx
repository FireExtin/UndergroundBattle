import { AstralPreview } from "./game/AstralPreview";
import { CityGallery } from "./game/CityScene";
import { GameApp } from "./game/GameApp";

// Purpose: The cloud game is the whole web client; the Go-era debugger was retired.
export default function App() {
  const params = new URLSearchParams(location.search);
  const trial=params.get('table');
  if ((trial==='3d'||trial==='midnight'||trial==='classic') && !params.has('invite'))
    return <AstralPreview initial={trial==='3d'?'astral':trial}/>;
  if (params.has('theatre') && !params.has('invite')) return <CityGallery theatre initial={params.get('theatre')!} />;
  if (params.has('cities') && !params.has('invite')) return <CityGallery initial={params.get('cities')!} />;
  return <GameApp />;
}
