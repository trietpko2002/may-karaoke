let token = '';
let player = null;
let lastItemId = null;
let lastRevision = -1;
let tab = 'youtube';
let currentState = null;
let editingLyricsFor = null;
let audioContext = null;
let localSource = null;
let pitchNode = null;
let compressorNode = null;
let analyserNode = null;
let meterBuffer = null;
let normalizationGain = 1;
let lastNormalizeUpdate = 0;
let gainNode = null;
let audioGraphReady = false;
let selectedOutput = null;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const api = async (path, data) => {
  const response = await fetch(path, data ? {method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({...data,token})} : {});
  const json = await response.json();
  if (!response.ok) throw new Error(json.error || 'Có lỗi xảy ra');
  return json;
};
function toast(msg){const t=$('toast');t.textContent=msg;t.classList.add('show');setTimeout(()=>t.classList.remove('show'),2500)}
function duration(v){if(!v)return 'Video';const m=Math.floor(v/60),s=Math.floor(v%60);return `${m}:${String(s).padStart(2,'0')}`}
function isFavorite(item){return (currentState?.favorites||[]).some(x=>x.id===item.id)}

function onYouTubeIframeAPIReady(){createPlayer()}
window.onYouTubeIframeAPIReady = onYouTubeIframeAPIReady;
function createPlayer(){
  if(player || !window.YT || !YT.Player)return;
  player=new YT.Player('ytPlayer',{height:'100%',width:'100%',videoId:'',playerVars:{autoplay:0,controls:1,rel:0,modestbranding:1,playsinline:1},events:{
    onReady:()=>{if(currentState){setPlayer(currentState);applySettings(currentState.settings||{})}},
    onStateChange:e=>{if(window.YT&&e.data===YT.PlayerState.ENDED)control('next')},
    onError:()=>toast('YouTube không thể phát video này.')
  }});
}

async function ensureAudioGraph(){
  const local=$('localPlayer');
  if(!window.AudioContext && !window.webkitAudioContext)return false;
  try{
    if(!audioContext){
      const Ctx=window.AudioContext||window.webkitAudioContext;
      audioContext=new Ctx();
      localSource=audioContext.createMediaElementSource(local);
      compressorNode=audioContext.createDynamicsCompressor();
      compressorNode.knee.value=18;compressorNode.ratio.value=3.5;compressorNode.attack.value=0.008;compressorNode.release.value=0.22;
      analyserNode=audioContext.createAnalyser();analyserNode.fftSize=2048;analyserNode.smoothingTimeConstant=0.35;meterBuffer=new Float32Array(analyserNode.fftSize);
      gainNode=audioContext.createGain();
      let connected=false;
      if(audioContext.audioWorklet && window.AudioWorkletNode){
        try{
          await audioContext.audioWorklet.addModule('/pitch-processor.js');
          pitchNode=new AudioWorkletNode(audioContext,'may-pitch-shifter');
          localSource.connect(pitchNode);pitchNode.connect(analyserNode);connected=true;
        }catch(err){console.warn('Pitch worklet unavailable:',err)}
      }
      if(!connected)localSource.connect(analyserNode);
      analyserNode.connect(compressorNode);compressorNode.connect(gainNode);gainNode.connect(audioContext.destination);
      audioGraphReady=true;
      if(selectedOutput)await applyAudioOutput(selectedOutput.deviceId, false);
      applySettings(currentState?.settings||{});
    }
    if(audioContext.state==='suspended')await audioContext.resume();
    return true;
  }catch(err){console.warn(err);return false}
}

function applySettings(settings={}){
  const tone=Number(settings.tone??0),tempo=Number(settings.tempo??1),volume=Number(settings.volume??85),normalize=!!settings.normalize;
  $('toneSlider').value=String(tone);$('toneValue').textContent=tone>0?`+${tone}`:String(tone);
  $('tempoSlider').value=String(tempo);$('tempoValue').textContent=`${tempo.toFixed(2)}×`;
  $('volumeSlider').value=String(volume);$('volumeValue').textContent=`${volume}%`;
  $('normalizeToggle').checked=normalize;
  const local=$('localPlayer');
  local.playbackRate=tempo;
  if('preservesPitch' in local)local.preservesPitch=true;
  else if('webkitPreservesPitch' in local)local.webkitPreservesPitch=true;
  local.volume=1;
  if(!normalize)normalizationGain=1;
  if(gainNode)gainNode.gain.setTargetAtTime((volume/100)*(normalize?normalizationGain:1),audioContext.currentTime,0.05);
  else local.volume=volume/100;
  if(compressorNode){
    compressorNode.threshold.setTargetAtTime(normalize?-25:0,audioContext.currentTime,0.05);
    compressorNode.ratio.setTargetAtTime(normalize?4:1,audioContext.currentTime,0.05);
    compressorNode.knee.setTargetAtTime(normalize?18:0,audioContext.currentTime,0.05);
  }
  if(pitchNode?.port)pitchNode.port.postMessage({semitones:tone});
  if(player){
    try{player.setVolume(volume)}catch(e){}
    try{
      const rates=player.getAvailablePlaybackRates?.()||[1];
      const rate=rates.reduce((best,x)=>Math.abs(x-tempo)<Math.abs(best-tempo)?x:best,rates[0]||1);
      player.setPlaybackRate(rate);
    }catch(e){}
  }
}

async function applyAudioOutput(deviceId, notify=true){
  try{
    if(audioContext){if(!audioContext.setSinkId){if(notify)toast('Trình duyệt chưa hỗ trợ đổi đầu ra cho luồng âm thanh đã xử lý.');return false}await audioContext.setSinkId(deviceId)}
    else if($('localPlayer').setSinkId){await $('localPlayer').setSinkId(deviceId)}
    else {if(notify)toast('Trình duyệt này chưa hỗ trợ chọn đầu ra riêng cho ứng dụng.');return false}
    const devices=await navigator.mediaDevices.enumerateDevices();
    selectedOutput=devices.find(d=>d.deviceId===deviceId)||{deviceId,label:'Thiết bị đã chọn'};
    localStorage.setItem('maykaraoke-output',deviceId);
    $('outputStatus').textContent=`Đang chọn: ${selectedOutput.label||'Thiết bị âm thanh'}`;
    if(notify)toast('Đã đổi thiết bị âm thanh cho tệp trên máy.');
    return true;
  }catch(err){if(notify)toast(`Không đổi được thiết bị: ${err.message}`);return false}
}

async function chooseAudioOutput(){
  try{
    if(!navigator.mediaDevices?.selectAudioOutput){toast('Trình duyệt chưa hỗ trợ chọn thiết bị đầu ra. Hãy dùng Chrome/Edge mới và mở ứng dụng trên máy tính.');return}
    const device=await navigator.mediaDevices.selectAudioOutput();
    selectedOutput=device;
    await ensureAudioGraph();
    const ok=await applyAudioOutput(device.deviceId,false);
    if(!ok){$('outputStatus').textContent=`Đã chọn ${device.label||'thiết bị'}, nhưng trình duyệt không hỗ trợ chuyển âm thanh của ứng dụng.`;return}
    toast('Đã áp dụng thiết bị đầu ra cho tệp trên máy. YouTube theo âm thanh trình duyệt/hệ thống.');
  }catch(err){if(err.name!=='NotAllowedError')toast(err.message||'Không chọn được thiết bị.');}
}

function favoriteButton(item){return `<button class="favorite-btn ${isFavorite(item)?'is-favorite':''}" data-fav="${esc(item.id)}" title="${isFavorite(item)?'Bỏ yêu thích':'Thêm yêu thích'}">${isFavorite(item)?'★':'☆'}</button>`}
function bindFavoriteButtons(items, root){root.querySelectorAll('[data-fav]').forEach(btn=>btn.addEventListener('click',async()=>{const item=items.find(x=>x.id===btn.dataset.fav);if(item)await toggleFavorite(item)}))}
async function toggleFavorite(item){const adding=!isFavorite(item);try{await api('/api/action',{action:adding?'favorite':'unfavorite',item});await refresh();if(tab==='favorites')renderFavorites();toast(adding?'Đã thêm vào yêu thích':'Đã bỏ khỏi yêu thích')}catch(e){toast(e.message)}}

function renderResults(items){
 const root=$('results');$('resultCount').textContent=`${items.length} kết quả`;
 if(!items.length){root.innerHTML='<div class="empty-state"><div class="empty-icon">♫</div><strong>Không tìm thấy bài phù hợp</strong><span>Thử từ khóa khác hoặc kiểm tra kết nối mạng.</span></div>';return;}
 root.innerHTML=items.map(x=>`<article class="result-item"><img class="result-thumb" src="${esc(x.thumbnail||'')}" onerror="this.style.opacity=.2" alt=""><div class="result-meta"><strong title="${esc(x.title)}">${esc(x.title)}</strong><span>${x.kind==='local'?'Thư viện máy':'YouTube'} · ${duration(x.duration)}</span></div><div class="result-actions">${favoriteButton(x)}<button class="add-btn" data-add="${esc(x.id)}">＋ Thêm</button></div></article>`).join('');
 root.querySelectorAll('[data-add]').forEach(btn=>btn.addEventListener('click',()=>{const item=items.find(x=>x.id===btn.dataset.add);if(item)addItem(item)}));
 bindFavoriteButtons(items,root);
}
async function addItem(item){try{if(item.kind==='local')ensureAudioGraph();await api('/api/action',{action:'add',item});toast('Đã thêm vào danh sách chờ');await refresh()}catch(e){toast(e.message)}}
function renderQueue(state){const q=state.queue||[];$('queueCount').textContent=q.length;$('queueDuration').textContent=`${q.length} bài`;
 if(!q.length){$('queueList').innerHTML='<div class="empty-queue">Chưa có bài hát nào trong danh sách.</div>';return;}
 $('queueList').innerHTML=q.map((x,i)=>`<div class="queue-row ${i===state.current?'current':''}"><span class="queue-num">${i===state.current?'♫':String(i+1).padStart(2,'0')}</span><div class="queue-info"><strong>${esc(x.title)}</strong><span>${x.kind==='local'?'Thư viện máy':'YouTube'} · ${i===state.current?'Đang chọn':'Trong hàng chờ'}</span></div><button class="remove-btn" data-remove="${i}" title="Xóa">×</button></div>`).join('');
 $('queueList').querySelectorAll('[data-remove]').forEach(b=>b.addEventListener('click',async()=>{try{await api('/api/action',{action:'remove',index:Number(b.dataset.remove)});await refresh()}catch(e){toast(e.message)}}));
}
function setPlayer(state){
 const item=state.current_item,placeholder=$('playerPlaceholder'),yt=$('ytPlayer'),local=$('localPlayer');
 applySettings(state.settings||{});
 if(!item){placeholder.style.display='flex';yt.style.display='none';local.style.display='none';$('nowTitle').textContent='Chưa có bài hát';$('nowSub').textContent='Hãy thêm bài vào danh sách chờ';lastItemId=null;renderLyrics('',0);return;}
 placeholder.style.display='none';$('nowTitle').textContent=item.title;$('nowSub').textContent=item.kind==='local'?'Thư viện máy':'Đang phát từ YouTube';const trackKey=`${item.id}:${state.current}`;
 if(editingLyricsFor!==item.id){editingLyricsFor=item.id;$('lyricsEditor').value=state.current_lyrics||'';$('lyricsStatus').textContent=state.current_lyrics?'Đã tải lời đồng bộ':'Chưa có lời .LRC'}
 if(item.kind==='local'){
   if(player?.pauseVideo)player.pauseVideo();yt.style.display='none';local.style.display='block';
   const src=item.url||('/media/'+encodeURIComponent(item.path));
   if(local.dataset.trackKey!==trackKey){normalizationGain=1;local.src=src;local.dataset.src=src;local.dataset.trackKey=trackKey;local.load();if(state.playing)ensureAudioGraph().then(()=>local.play().catch(()=>{}));}
   if(state.playing){ensureAudioGraph().then(()=>local.play().catch(()=>{}));}else if(!local.paused)local.pause();
 }else{
   local.pause();local.style.display='none';yt.style.display='block';
   const id=item.id;
   if(player?.loadVideoById&&trackKey!==lastItemId){player.loadVideoById(id);lastItemId=trackKey;}
   else if(player?.cueVideoById&&!lastItemId){player.cueVideoById(id);lastItemId=trackKey;}
   if(player){if(state.playing&&player.playVideo)player.playVideo();if(!state.playing&&player.pauseVideo)player.pauseVideo();}
 }
 renderLyrics(state.current_lyrics||'',0);
}
function parseLrc(text){
 const lines=[];
 for(const raw of String(text||'').split(/\r?\n/)){
  const matches=[...raw.matchAll(/\[(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?\]/g)];
  const lyric=raw.replace(/\[[^\]]+\]/g,'').trim();
  for(const m of matches){const frac=(m[3]||'0').padEnd(3,'0').slice(0,3);const seconds=Number(m[1])*60+Number(m[2])+Number(frac)/1000;if(lyric)lines.push({time:seconds,text:lyric})}
 }
 return lines.sort((a,b)=>a.time-b.time);
}
function renderLyrics(text,time){
 const overlay=$('lyricsOverlay');const lines=parseLrc(text);
 if(!lines.length){overlay.hidden=true;return}
 let active=-1;for(let i=0;i<lines.length;i++){if(lines[i].time<=time)active=i;else break;}
 overlay.hidden=false;$('lyricCurrent').textContent=active>=0?lines[active].text:'♪';$('lyricNext').textContent=lines[active+1]?.text||'';
}
function getCurrentTime(){
 try{const item=currentState?.current_item;if(item?.kind==='local')return $('localPlayer').currentTime||0;if(player?.getCurrentTime)return player.getCurrentTime()}catch(e){}
 return 0;
}
function normalizeAudioTick(){
 const now=performance.now();if(now-lastNormalizeUpdate<100)return;lastNormalizeUpdate=now;
 const settings=currentState?.settings||{};
 if(analyserNode&&meterBuffer&&gainNode&&currentState?.playing&&currentState?.current_item?.kind==='local'&&settings.normalize){
  analyserNode.getFloatTimeDomainData(meterBuffer);let sum=0;for(let i=0;i<meterBuffer.length;i++)sum+=meterBuffer[i]*meterBuffer[i];
  const rms=Math.sqrt(sum/meterBuffer.length);
  if(rms>0.012){const desired=Math.max(0.62,Math.min(2.2,0.125/rms));const smoothing=desired<normalizationGain?0.18:0.035;normalizationGain+=(desired-normalizationGain)*smoothing;
   const volume=Number(settings.volume??85)/100;gainNode.gain.setTargetAtTime(volume*normalizationGain,audioContext.currentTime,0.12);}
 }else if(gainNode&&audioContext){const volume=Number(settings.volume??85)/100;gainNode.gain.setTargetAtTime(volume,audioContext.currentTime,0.18);}
}
function lyricTick(){if(currentState?.current_item)renderLyrics(currentState.current_lyrics||'',getCurrentTime());normalizeAudioTick();requestAnimationFrame(lyricTick)}
async function refresh(){try{const state=await api('/api/state');currentState=state;renderQueue(state);if(state.revision!==lastRevision){setPlayer(state);lastRevision=state.revision;}$('playBtn').textContent=state.playing?'❚❚':'▶';}catch(e){}}
async function control(action){try{if(action==='play')await ensureAudioGraph();await api('/api/action',{action});await refresh()}catch(e){toast(e.message)}}
async function renderLibrary(){try{const data=await api('/api/library');const items=data.items||[];$('resultCount').textContent=`${items.length} tệp`;renderResults(items)}catch(e){toast(e.message)}}
async function renderFavorites(){try{const data=await api('/api/favorites');const items=data.items||[];$('resultCount').textContent=`${items.length} bài`;renderResults(items)}catch(e){toast(e.message)}}
function activateTab(next){document.querySelectorAll('.tab').forEach(x=>x.classList.toggle('active',x.dataset.tab===next));tab=next;
 if(next==='library'){$('resultEyebrow').textContent='THƯ VIỆN CỦA BẠN';$('resultHeading').textContent='Video trên máy tính';renderLibrary();}
 else if(next==='favorites'){$('resultEyebrow').textContent='DANH SÁCH ĐÃ LƯU';$('resultHeading').textContent='Bài hát yêu thích';renderFavorites();}
 else{$('resultEyebrow').textContent='KẾT QUẢ TÌM KIẾM';$('resultHeading').textContent='Bài hát gợi ý';}
}

$('searchForm').addEventListener('submit',async e=>{e.preventDefault();const q=$('query').value.trim();if(!q)return;$('searchButton').disabled=true;$('searchButton').textContent='Đang tìm';try{const data=await api('/api/search',{q});activateTab('youtube');renderResults(data.items||[])}catch(err){toast(err.message)}finally{$('searchButton').disabled=false;$('searchButton').textContent='Tìm bài'}});
$('prevBtn').onclick=()=>control('previous');$('nextBtn').onclick=()=>control('next');$('playBtn').onclick=()=>control(currentState?.playing?'pause':'play');$('clearBtn').onclick=()=>control('clear');$('refreshQueue').onclick=refresh;
$('openTv').onclick=()=>window.open('/tv?token='+encodeURIComponent(token),'_blank');$('openRemote').onclick=()=>showQr();$('showQr').onclick=()=>showQr();
async function showQr(){try{const info=await api('/api/info');$('qrImage').src='/api/qr?ts='+Date.now();$('remoteAddress').textContent=info.remote_url;$('qrModal').hidden=false;$('copyAddress').onclick=async()=>{await navigator.clipboard.writeText(info.remote_url);toast('Đã sao chép liên kết')}}catch(e){toast(e.message)}}
$('closeQr').onclick=()=>{$('qrModal').hidden=true};$('qrModal').addEventListener('click',e=>{if(e.target===$('qrModal'))$('qrModal').hidden=true});
document.querySelectorAll('.tab').forEach(b=>b.onclick=()=>activateTab(b.dataset.tab));

async function saveSettings(){
 const settings={tone:Number($('toneSlider').value),tempo:Number($('tempoSlider').value),volume:Number($('volumeSlider').value),normalize:$('normalizeToggle').checked};
 try{await api('/api/action',{action:'settings',settings});currentState=await api('/api/state');applySettings(currentState.settings);lastRevision=-1;await refresh()}catch(e){toast(e.message)}
}
let settingsTimer=null;
['toneSlider','tempoSlider','volumeSlider','normalizeToggle'].forEach(id=>$(id).addEventListener('input',()=>{
 const settings={tone:Number($('toneSlider').value),tempo:Number($('tempoSlider').value),volume:Number($('volumeSlider').value),normalize:$('normalizeToggle').checked};
 if(currentState)currentState.settings=settings;
 $('toneValue').textContent=settings.tone>0?`+${settings.tone}`:String(settings.tone);$('tempoValue').textContent=`${settings.tempo.toFixed(2)}×`;$('volumeValue').textContent=`${settings.volume}%`;
 applySettings(settings);clearTimeout(settingsTimer);settingsTimer=setTimeout(saveSettings,250);
}));
$('chooseOutput').onclick=chooseAudioOutput;
$('localPlayer').addEventListener('ended',()=>control('next'));
$('localPlayer').addEventListener('timeupdate',()=>renderLyrics(currentState?.current_lyrics||'',$('localPlayer').currentTime||0));
$('saveLyrics').onclick=async()=>{
 const item=currentState?.current_item;if(!item){toast('Hãy chọn bài hát trước khi lưu lời.');return}
 const text=$('lyricsEditor').value;
 if(text&&!parseLrc(text).length){toast('Chưa tìm thấy mốc thời gian LRC hợp lệ, ví dụ [00:12.50].');return}
 try{await api('/api/action',{action:'lyrics_save',item_id:item.id,text});editingLyricsFor=null;lastRevision=-1;await refresh();toast('Đã lưu lời cho bài hát.')}catch(e){toast(e.message)}
};
$('clearLyrics').onclick=async()=>{const item=currentState?.current_item;if(!item){toast('Chưa chọn bài hát.');return}try{await api('/api/action',{action:'lyrics_clear',item_id:item.id});$('lyricsEditor').value='';editingLyricsFor=item.id;lastRevision=-1;await refresh();toast('Đã xóa lời đồng bộ.')}catch(e){toast(e.message)}};
$('lrcFile').onchange=async e=>{const file=e.target.files?.[0];if(!file)return;try{$('lyricsEditor').value=await file.text();$('lyricsStatus').textContent=`Đã mở ${file.name}`;toast('Đã nạp lời. Kiểm tra rồi bấm Lưu lời.')}catch(err){toast('Không đọc được tệp lời.')}e.target.value=''};

(async()=>{
 try{const info=await api('/api/info');token=new URL(info.remote_url).searchParams.get('token')||'';$('serverAddress').textContent=`Điện thoại: ${info.remote_url}`;}catch(e){}
 const remembered=localStorage.getItem('maykaraoke-output');if(remembered)selectedOutput={deviceId:remembered,label:'Thiết bị đã lưu'};
 await refresh();setInterval(refresh,1100);requestAnimationFrame(lyricTick);
})();
