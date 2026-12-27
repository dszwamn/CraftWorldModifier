'use strict';

window.CTWStructureGates = async function({
  dialog, escape, invoke, toast, map, mapViewport, mapPalette, current, canEdit,
  enableEdit, refresh, locate, initialCell
}) {
  const {pid,signature,world_session,width,height} = map;
  const owner = {expected_pid:pid,expected_signature:signature,expected_world_session:world_session};
  const same = r => r?.pid === pid && r.signature === signature && r.world_session === world_session;
  const wrongOwner = r => r?.ok === true ? !same(r) :
    ['pid','signature','world_session'].some(k=>r?.[k] != null && r[k] !== owner['expected_'+k]);
  const count = n => Number.isSafeInteger(n) && n >= 0;
  const text = s => typeof s === 'string' && !!s.trim();
  const error = e => String(e?.message || e || '未返回原因');
  const validMap = m => m?.ok === true && same(m) && m.width === width && m.height === height &&
    count(width) && width > 0 && count(height) && height > 0 &&
    m.front?.length === width*height && m.w2?.length === width*height;
  const live = () => validMap(map) && current() === true;
  const structure = p => p?.id === 'portal' || p?.id === 'primal_portal';
  const valid = p => structure(p) && count(p.serial) && p.serial > 0 &&
    count(p.col) && p.col < width && count(p.row) && p.row < height &&
    text(p.token) && p.token.length === 64 && text(p.name) && typeof p.ready === 'boolean' &&
    (p.active === null || typeof p.active === 'boolean') && Array.isArray(p.parts) &&
    (p.parts.length === 0 || (p.parts.length === 5 && p.parts.every(v=>typeof v === 'boolean')));
  const sameCell = (a,b) => a.col === b?.col && a.row === b?.row;
  const sameGate = (a,b) => sameCell(a,b) && a.serial === b.serial && a.id === b.id;
  const xy = p => `(${p.col}, ${p.row})`;
  const label = p => `#${p.serial} ${p.name} ${xy(p)}`;
  const missing = p => p.parts.filter(v=>!v).length;

  dialog('激活结构传送门', `
    <div id="structure-gates" data-phase="browse">
      <div class="sg-body">
        <div class="sg-map">
          <div class="sg-row sg-tools">
            <strong>本局地图</strong><span data-gate-size></span>
            <div class="sg-row sg-zoom">
              <button type="button" class="btn small" data-gate-zoom-out aria-label="缩小">−</button>
              <span data-gate-zoom>100%</span>
              <button type="button" class="btn small" data-gate-zoom-in aria-label="放大">＋</button>
            </div>
            <button type="button" class="btn small" data-gate-fit>适配全图</button>
            <button type="button" class="btn small" data-gate-refresh>刷新地图</button>
          </div>
          <div class="sg-stage">
            <canvas data-gate-map aria-label="本局地图，点击编号选门，也可在右侧列表选择"></canvas>
          </div>
          <div class="sg-row sg-key">
            <span data-state="ready">可激活</span><span data-state="active">已激活</span>
            <span data-state="other">仅定位</span><span class="sg-picked">已选中</span>
            <span data-gate-hover>滚轮缩放 · 拖动平移 · 点击编号选门</span>
          </div>
        </div>
        <aside class="sg-side">
          <div class="sg-row"><strong>结构传送门</strong><span data-gate-count></span></div>
          <div data-gate-list role="group" aria-label="按编号选择传送门"></div>
          <div class="sg-detail" data-gate-detail>
            <div class="sg-row"><strong data-gate-title></strong><span data-gate-active></span></div>
            <div class="sg-row"><span data-gate-coords></span>
              <button type="button" class="btn small" data-gate-locate>在主图定位</button>
            </div>
            <div class="sg-row"><b>传送门部件</b><span data-gate-total></span></div>
            <div data-gate-parts></div>
            <div data-gate-note></div>
          </div>
        </aside>
      </div>
      <div data-gate-receipt hidden role="status"></div>
      <div class="sg-row sg-actions">
        <div data-gate-status role="status"></div>
        <span data-gate-countdown hidden></span>
        <button type="button" class="btn primary" data-gate-preview>预览激活</button>
        <button type="button" class="btn primary" data-gate-confirm hidden>确认激活</button>
        <button type="button" class="btn" data-gate-cancel hidden>取消</button>
      </div>
    </div>`);
  const root = document.getElementById('structure-gates');
  const get = id => root.querySelector('[data-gate-'+id+']');
  const list = get('list'), canvas = get('map'), stage = canvas.parentElement;
  const preview = get('preview'), confirm = get('confirm'), cancel = get('cancel');
  const receipt = get('receipt'), countdown = get('countdown');
  const gates = new Map(), submitted = new Set();
  let selected = null, review = null, busy = '', ticket = 0, stale = false, needsMap = false;
  let editing = false;
  const alive = id => root.isConnected && id === ticket;
  const locked = () => stale || busy === 'scan' || busy === 'apply';
  const sent = p => submitted.has(p.serial) || submitted.has(p.token);
  const complete = p => p?.active === true && p.parts.length === 5 && missing(p) === 0;
  const ready = p => !!p && p.ready && p.active != null && !complete(p) && p.parts.length === 5 && !sent(p);
  const state = p => complete(p) ? 'active' : ready(p) ? 'ready' : 'other';
  const active = p => p.active == null ? '状态未知' : complete(p) ? '已激活' : p.active ? '部件不全' : '未激活';
  const parts = p => p.parts.length ? (5-missing(p))+' / 5 件' : '部件未知';
  function status(message,tone='') {
    get('status').textContent = message;
    get('status').dataset.tone = tone;
  }
  function controls() {
    editing = canEdit() === true;
    const applying = busy === 'apply', waiting = busy === 'preview';
    root.dataset.phase = applying ? 'apply' : review ? 'confirm' : 'browse';
    root.setAttribute('aria-busy',String(!!busy));
    list.inert = locked();
    get('refresh').disabled = locked();
    get('locate').disabled = locked() || !!busy || !!review || !selected;
    preview.hidden = applying || !!review;
    preview.disabled = locked() || !!busy || !ready(selected) || (!editing && !enableEdit);
    preview.textContent = waiting ? '正在核对…' : !editing && !enableEdit ? '仅可查看' :
      !editing && ready(selected) ? '开启编辑并预览' : '预览激活';
    confirm.hidden = !review && !applying;
    confirm.disabled = !review || !editing || locked();
    confirm.textContent = applying ? '正在激活…' : '确认激活';
    cancel.hidden = !review && !waiting;
    countdown.hidden = !review;
    if (review) updateClock();
  }
  function updateClock() {
    const seconds = Math.max(0,Math.ceil((review.expires-Date.now())/1000));
    const remaining = '剩余 '+seconds+' 秒';
    if (countdown.textContent !== remaining) countdown.textContent = remaining;
  }
  function details() {
    const p = review?.portal || selected;
    get('title').title = get('title').textContent = p ? `#${p.serial} ${p.name}` : '尚未选择传送门';
    get('active').textContent = p ? active(p) : '';
    get('active').dataset.state = p ? state(p) : '';
    get('coords').textContent = p ? '坐标 '+xy(p) : '坐标 —';
    get('total').textContent = p ? parts(p) : '— / 5 件';
    get('parts').innerHTML = Array.from({length:5},(_,i)=>{
      const v = p?.parts[i];
      const word = !p ? '—' : v == null ? '未知' : v ? '已有' : review ? '待补' : '缺少';
      return `<span data-gate-part="${i+1}" data-state="${v == null ? 'unknown' : v ? 'present' : 'missing'}">
        <b>${i+1}</b>${word}</span>`;
    }).join('');
    const notes = [];
    if (!p) notes.push('选门和定位无需开启地图编辑。');
    else {
      if ([...gates.values()].some(g=>g !== selected && sameCell(g,p))) notes.push('同格有多座门，请核对编号。');
      if (text(p.note)) notes.push(p.note);
      else if (complete(p)) notes.push('这座门已激活。');
      else if (!ready(p)) notes.push('当前仅可查看和定位。');
      else notes.push(missing(p) ? `还缺 ${missing(p)} 个部件。` : '部件已齐，无需补件。');
    }
    get('note').textContent = notes.join(' ');
    get('note').scrollTop = 0;
    controls();
    queue();
  }
  function hint() {
    if (!gates.size) return status('本局未找到主传送门或原始传送门。');
    if (!selected) return status('选择一座结构传送门。相邻或同格的门可在右侧按编号选择。');
    if (complete(selected)) return status('这座门已激活，无需重复操作。');
    if (sent(selected)) return status('这座门已提交过激活请求，请在游戏中核对，勿重复提交。','warn');
    if (!ready(selected)) return status('这座门当前不可激活，可在主图定位。');
    if (!editing && !enableEdit) return status('当前仅可查看和定位。');
    status('仅激活所选的门。请先预览，再核对编号、坐标和缺少的部件。');
  }
  function clearReview() {
    ++ticket;
    review = null;
    busy = '';
  }
  function dismiss(message,tone='') {
    clearReview();
    details();
    status(message,tone);
  }
  function invalidate() {
    stale = true;
    gates.clear();
    selected = null;
    markers = [];
    hover.textContent = '';
    get('zoom-in').disabled = get('zoom-out').disabled = get('fit').disabled = true;
    list.replaceChildren();
    get('count').textContent = '';
    dismiss('地图或游戏会话已变化，请关闭弹窗后重新打开。','error');
  }
  function choose(p,center=false) {
    if (locked() || !root.isConnected) return;
    if (!live()) return invalidate();
    clearReview();
    selected = p;
    list.querySelector('[aria-pressed="true"]')?.setAttribute('aria-pressed','false');
    if (p) {
      const row = list.querySelector(`[data-gate-serial="${p.serial}"]`);
      row.setAttribute('aria-pressed','true');
      row.scrollIntoView({block:'nearest'});
      if (center && zoom > 1) { cx = p.col+.5; cy = p.row+.5; resize(); }
    }
    details();
    hint();
  }
  list.onclick = e => {
    const row = e.target.closest('[data-gate-serial]');
    if (row) choose(gates.get(Number(row.dataset.gateSerial)),true);
  };
  get('locate').onclick = () => {
    if (locked() || busy || review || !selected || !root.isConnected) return;
    if (!live()) return invalidate();
    const {col,row,name,id,serial} = selected;
    (root.closest('.dialog-overlay') || root.closest('.dialog') || root).remove();
    locate({col,row,name,id,serial});
  };

  // 相机只持有地图坐标。缩放改变每格像素数，编号始终按屏幕尺寸绘制。
  const clamp = (n,a,b) => Math.max(a,Math.min(b,n));
  const colors = {active:'#7be1b0',ready:'#8ed8ff',other:'#c6cdd6'};
  const hover = get('hover'), help = hover.textContent;
  let plane = null, revision, view = null, markers = [], frame = 0;
  let zoom = 1, cx = width/2, cy = height/2, drag = null, moved = false;
  function queue() {
    if (!frame && root.isConnected) frame = requestAnimationFrame(draw);
  }
  function terrain() {
    mapPalette?.update?.(map);
    revision = mapPalette?.revision?.();
    plane = mapViewport.overview(map,'both',false);
    get('size').textContent = width+' × '+height;
    queue();
  }
  function resize() {
    const unit = Math.min(stage.clientWidth/width,stage.clientHeight/height);
    if (!unit || !plane || stale) return;
    const max = Math.max(2,48/unit);
    zoom = clamp(zoom,1,max);
    const s = unit*zoom, w = Math.min(stage.clientWidth,width*s), h = Math.min(stage.clientHeight,height*s);
    const dx = w/(2*s), dy = h/(2*s);
    cx = clamp(cx,dx,width-dx);
    cy = clamp(cy,dy,height-dy);
    view = {left:cx-dx,top:cy-dy,s,w,h,max};
    canvas.style.width = w+'px';
    canvas.style.height = h+'px';
    get('zoom').textContent = Math.round(zoom*100)+'%';
    get('zoom-out').disabled = zoom <= 1;
    get('zoom-in').disabled = zoom >= max;
    markers = [];
    queue();
  }

  // 同格和邻近标记错开放置，细线保留实际落点。命中只使用绘制过的编号。
  function drawMarkers(ctx,{left,top,s,w,h}) {
    markers = [];
    for (const p of gates.values()) {
      const x = (p.col+.5-left)*s, y = (p.row+.5-top)*s;
      if (x < 0 || y < 0 || x > w || y > h) continue;
      const r = Math.max(12,Math.min(26,5+String(p.serial).length*3.5));
      const a = clamp(x,r+6,w-r-6), b = clamp(y,r+6,h-r-6);
      let u = a, v = b;
      for (let i=0;i<16 && markers.some(m=>Math.hypot(u-m.u,v-m.v)<r+m.r+8);i++) {
        const angle = i*Math.PI/4, d = (2*r+9)*(i<8 ? 1 : 2);
        u = clamp(a+d*Math.cos(angle),r+6,w-r-6);
        v = clamp(b+d*Math.sin(angle),r+6,h-r-6);
      }
      markers.push({p,x,y,r,u,v});
    }
    markers.sort((a,b)=>Number(a.p===selected)-Number(b.p===selected));
    const ink = '#102233', gold = '#ffd168';
    function circle(x,y,r,fill,stroke,line) {
      ctx.beginPath();
      ctx.arc(x,y,r,0,2*Math.PI);
      ctx.fillStyle = fill;
      ctx.fill();
      ctx.lineWidth = line;
      ctx.strokeStyle = stroke;
      ctx.stroke();
    }
    for (const {p,x,y,u,v,r} of markers) {
      if (Math.hypot(x-u,y-v)<=r) continue;
      const color = p === selected ? gold : '#f5fbff';
      ctx.beginPath();
      ctx.moveTo(x,y);
      ctx.lineTo(u,v);
      ctx.strokeStyle = ink; ctx.lineWidth = 4; ctx.stroke();
      ctx.strokeStyle = color; ctx.lineWidth = 1.8; ctx.stroke();
      circle(x,y,3,color,ink,1.5);
    }
    ctx.font = 'bold 13px "Segoe UI", sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (const {p,u,v,r} of markers) {
      if (p === selected) circle(u,v,r+5,gold,ink,2);
      circle(u,v,r,p === selected ? gold : colors[state(p)],ink,2.5);
      ctx.fillStyle = ink;
      ctx.fillText(String(p.serial),u,v+.5,2*r-4);
    }
  }
  function draw() {
    frame = 0;
    if (!root.isConnected || !view || !plane) return;
    const {left,top,s,w,h} = view;
    const scale = Math.min(2,window.devicePixelRatio || 1,4096/w,3072/h);
    const a = Math.max(1,Math.round(w*scale)), b = Math.max(1,Math.round(h*scale));
    if (canvas.width !== a || canvas.height !== b) { canvas.width = a; canvas.height = b; }
    const ctx = canvas.getContext('2d');
    ctx.setTransform(a/w,0,0,b/h,0,0);
    ctx.clearRect(0,0,w,h);
    if (stale || needsMap) return;
    if (s>=7 && mapViewport.previewTerrain) {
      mapViewport.previewTerrain(ctx,map,{left,top,s,w,h});
    } else {
      const sky = ctx.createLinearGradient(0,-top*s,0,(height-top)*s);
      sky.addColorStop(0,'#24475c'); sky.addColorStop(.28,'#325362'); sky.addColorStop(1,'#11181f');
      ctx.fillStyle = sky;
      ctx.fillRect(0,0,w,h);
      ctx.imageSmoothingEnabled = s<1;
      ctx.drawImage(plane,-left*s,-top*s,width*s,height*s);
    }
    drawMarkers(ctx,view);
  }
  function pixel(e) {
    const rect = canvas.getBoundingClientRect();
    return {x:(e.clientX-rect.left)*view.w/rect.width,y:(e.clientY-rect.top)*view.h/rect.height};
  }
  function hit({x,y}) {
    for (let i=markers.length-1;i>=0;i--) {
      const {p,u,v,r} = markers[i];
      if (Math.hypot(x-u,y-v)<=r+3) return p;
    }
    return null;
  }
  function scale(factor,e) {
    if (!view || drag || stale) return;
    const next = clamp(zoom*factor,1,view.max);
    if (e) {
      const {x,y} = pixel(e);
      const delta = (1-zoom/next)/view.s;
      cx += (x-view.w/2)*delta;
      cy += (y-view.h/2)*delta;
    } else if (selected && factor>1) {
      cx = selected.col+.5; cy = selected.row+.5;
    }
    zoom = next;
    resize();
  }
  get('zoom-in').onclick = () => scale(1.5);
  get('zoom-out').onclick = () => scale(1/1.5);
  get('fit').onclick = () => { zoom = 1; cx = width/2; cy = height/2; resize(); };
  canvas.onwheel = e => {
    e.preventDefault();
    e.stopPropagation();
    if (e.deltaY) scale(e.deltaY<0 ? 1.25 : .8,e);
  };
  canvas.onpointerdown = e => {
    if (e.button || !view || drag || stale) return;
    moved = false;
    drag = {id:e.pointerId,x:e.clientX,y:e.clientY,cx,cy,s:view.s};
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove = e => {
    if (!view || stale) return;
    if (drag) {
      if (drag.id !== e.pointerId) return;
      const dx = e.clientX-drag.x, dy = e.clientY-drag.y;
      if (!moved && Math.hypot(dx,dy)<4) return;
      moved = true;
      canvas.style.cursor = 'grabbing';
      hover.textContent = '拖动平移 · 松开结束';
      cx = drag.cx-dx/drag.s; cy = drag.cy-dy/drag.s;
      return resize();
    }
    const pos = pixel(e), p = hit(pos);
    const col = Math.floor(view.left+pos.x/view.s), row = Math.floor(view.top+pos.y/view.s);
    hover.textContent = p ? label(p)+' · '+active(p) : xy({col,row})+' · 滚轮缩放 · 拖动平移';
    canvas.style.cursor = p ? 'pointer' : zoom>1 ? 'grab' : 'crosshair';
  };
  canvas.onpointerup = canvas.onpointercancel = canvas.onlostpointercapture = e => {
    if (drag?.id !== e.pointerId) return;
    if (e.type === 'pointerup') canvas.onpointermove(e);
    else moved = true;
    drag = null;
    canvas.style.cursor = '';
    hover.textContent = help;
  };
  canvas.onpointerleave = () => { hover.textContent = help; };
  canvas.onclick = e => {
    if (view && !drag && !moved && !locked()) {
      const p = hit(pixel(e));
      if (p && gates.get(p.serial) === p) choose(p);
    }
    moved = false;
  };
  root.addEventListener('map-textures',queue);

  function populate(portals,first,previous) {
    if (!Array.isArray(portals)) throw Error('未收到传送门列表');
    for (const p of portals) {
      if (!structure(p)) continue;
      if (!valid(p) || gates.has(p.serial)) throw Error('传送门记录不完整或编号重复');
      gates.set(p.serial,{...p,parts:p.parts.slice()});
    }
    const rows = [...gates.values()];
    get('count').textContent = `共 ${rows.length} 座 · ${rows.filter(ready).length} 座可激活`;
    list.innerHTML = rows.map(p=>`
      <button type="button" data-gate-serial="${p.serial}" data-state="${state(p)}" aria-pressed="false">
        <span class="sg-number">#${p.serial}</span>
        <span class="sg-name"><b>${escape(p.name)}</b><span>${xy(p)}</span></span>
        <span class="sg-info"><b>${ready(p) ? '可激活' : complete(p) ? '已激活' : '仅定位'}</b>
          <span>${parts(p)}</span></span>
      </button>`).join('') || '<div class="sg-empty">未找到结构传送门</div>';
    list.scrollTop = 0;
    // 初选只认唯一匹配格。刷新时不能用旧序号选中新对象。
    const matches = first ? rows.filter(p=>sameCell(p,initialCell)) :
      rows.filter(p=>sameGate(p,previous) && p.token === previous.token);
    busy = '';
    choose(matches.length === 1 ? matches[0] : null);
  }
  async function scan(first=false,previous=selected) {
    if (locked() || !root.isConnected) return;
    if (!needsMap && !live()) return invalidate();
    clearReview();
    const id = ticket;
    busy = 'scan';
    selected = null;
    gates.clear();
    markers = [];
    list.replaceChildren();
    hover.textContent = help;
    get('count').textContent = '读取中…';
    details();
    try {
      if (!first) {
        needsMap = true;
        status('正在刷新本局地图…');
        const next = await refresh();
        if (!alive(id)) return;
        if (!next) throw Error('主图刷新失败');
        if (!validMap(next) || !current()) return invalidate();
        map = next;
        needsMap = false;
      }
      terrain();
      resize();
      status('正在读取结构传送门…');
      const result = await invoke('scan_structure_portals',{...owner});
      if (!alive(id)) return;
      if (!live() || wrongOwner(result)) return invalidate();
      if (result?.ok !== true) throw Error(result?.error || '扫描失败');
      populate(result.portals,first,previous);
    } catch (e) {
      if (!alive(id)) return;
      gates.clear();
      get('count').textContent = '读取失败';
      dismiss(error(e)+'，请点击“刷新地图”重新读取。','error');
    }
  }
  get('refresh').onclick = () => scan();
  cancel.onclick = () => {
    if (review || busy === 'preview') dismiss('已取消，未提交激活。');
  };
  function loseFocus() {
    if (root.isConnected && (review || busy === 'preview')) {
      dismiss('窗口已失去焦点，确认已取消，请重新预览。','warn');
    }
  }
  const hide = () => { if (document.hidden) loseFocus(); };
  window.addEventListener('blur',loseFocus);
  document.addEventListener('visibilitychange',hide);

  function matches(p) {
    return valid(p) && ready(p) && ready(selected) && sameGate(p,selected) &&
      p.token === selected.token && p.name === selected.name && p.active === selected.active &&
      p.parts.every((v,i)=>v === selected.parts[i]);
  }
  preview.onclick = async e => {
    if (!root.isConnected || stale || busy || review || e.detail>1 || !ready(selected)) return;
    if (!live()) return invalidate();
    const id = ++ticket, {serial,token} = selected;
    busy = 'preview';
    controls();
    try {
      if (!editing) {
        if (!enableEdit) throw Error('当前仅可查看');
        status('正在开启地图编辑…');
        const enabled = await enableEdit();
        if (!alive(id)) return;
        if (!live()) return invalidate();
        if (enabled !== true || !canEdit()) throw Error('未能开启地图编辑');
      }
      status('正在核对 '+label(selected)+' 的部件…');
      const expires = Date.now()+120000;
      const r = await invoke('preview_structure_activation',{...owner,serial,token});
      if (!alive(id)) return;
      if (!live() || wrongOwner(r)) return invalidate();
      if (r?.ok !== true) throw Error(r?.error || '未收到预览');
      if (!canEdit() || !matches(r.portal) || !text(r.confirmation)) {
        throw Error('预览与选中的门或编辑状态不一致，请刷新后重试');
      }
      if (Date.now()>=expires) throw Error('预览已过期');
      const portal = {...r.portal,parts:r.portal.parts.slice()};
      review = {portal,confirmation:r.confirmation,expires};
      busy = '';
      details();
      const numbers = portal.parts.flatMap((v,i)=>v ? [] : [i+1]);
      const action = numbers.length ? `将补齐 ${numbers.length} 个部件（第 ${numbers.join('、')} 件）` : '5 个部件已齐，无需补件';
      status(`仅激活 ${label(portal)}，${action}。请核对后确认。`,'warn');
    } catch (e) {
      if (alive(id)) dismiss('无法预览，'+error(e)+'。未提交激活。','error');
    }
  };

  function report(message,ok) {
    if (!root.isConnected) return toast(message);
    receipt.hidden = false;
    receipt.dataset.tone = ok ? 'ok' : 'error';
    receipt.textContent = message;
    receipt.scrollTop = 0;
  }
  confirm.onclick = async e => {
    if (!root.isConnected || stale || busy || !review || e.detail>1) return;
    if (!live()) return invalidate();
    const {portal,confirmation,expires} = review;
    if (Date.now()>=expires) return dismiss('预览已过期，请重新预览。','warn');
    if (!canEdit() || !matches(portal)) return dismiss('选门或编辑状态已变化，请重新预览。','warn');

    // 在发出请求前消费本次确认，任何回调都不能复用它。
    const {serial,token} = portal;
    clearReview();
    busy = 'apply';
    receipt.hidden = true;
    controls();
    status('正在激活 '+label(portal)+' 并核验部件…');
    let r;
    try {
      r = await invoke('apply_structure_activation',{...owner,serial,token,confirmation});
    } catch (e) {
      r = {ok:false,error:error(e)};
    }
    if (!live() || wrongOwner(r)) {
      report(label(portal)+' 的回执无法核对，会话已变化，请检查原存档，勿重复提交。',false);
      if (root.isConnected) invalidate();
      return;
    }
    const updated = r?.portal;
    const ok = r?.ok === true && r.submitted === true && r.verified === true &&
      valid(updated) && sameGate(updated,portal) && updated.active === true &&
      updated.parts.length === 5 && missing(updated) === 0 && r.added === missing(portal);
    const notSent = r?.ok === false && r.submitted === false && !(r.added>0);
    const result = ok ? '激活成功' : notSent ? '激活失败，未提交' :
      r?.submitted === true ? '已提交，激活结果未核验' : '提交结果未知';
    const actual = count(r?.added) ? `实际新增 ${r.added} 个部件` : '';
    report([result,label(portal),actual,ok ? '' : r?.error || '回执不完整或与预览不一致',
      ok || notSent ? '' : '请核对游戏状态，勿重复提交。'].filter(Boolean).join('　'),ok);
    if (notSent) {
      if (root.isConnected) dismiss('本次确认已失效，请核对回执后重新预览。','error');
      return;
    }
    // 传输失败也可能已送达。只刷新地图与列表，不重试激活。
    submitted.add(serial);
    submitted.add(token);
    busy = '';
    if (root.isConnected) await scan(false,ok ? updated : portal);
    else {
      try { if (!await refresh()) toast('主图未刷新，请手动核对。'); }
      catch { toast('主图未刷新，请手动核对。'); }
    }
  };

  const observer = new ResizeObserver(resize);
  observer.observe(stage);
  const timer = setInterval(()=>{
    if (!root.isConnected) {
      clearInterval(timer);
      observer.disconnect();
      window.removeEventListener('blur',loseFocus);
      document.removeEventListener('visibilitychange',hide);
      if (frame) cancelAnimationFrame(frame);
      review = null;
      return;
    }
    if (locked() || needsMap) return;
    if (!live()) return invalidate();
    if (mapPalette?.revision?.() !== revision) terrain();
    if (review) {
      if (Date.now()>=review.expires) dismiss('预览已过期，请重新预览。','warn');
      else if (!canEdit()) dismiss('地图编辑已关闭，请重新预览。','warn');
      else updateClock();
    } else if (!busy && canEdit() !== editing) controls();
  },250);

  if (!pid || !signature || !world_session || !live()) return invalidate();
  await scan(true);
};
