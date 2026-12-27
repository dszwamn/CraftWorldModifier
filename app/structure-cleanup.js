'use strict';
// The scan is a read-only snapshot. Only the confirmation handler can consume a preview.
window.CTWStructureCleanup = async function({
  dialog, escape, invoke, toast, map, mapViewport, current, canEdit, enableEdit,
  locate, refresh, initialIndex, initialCell
}) {
  const colors = ['', '#f0b667', '#4ebeb0', '#b39ae0'];
  const layers = ['', '前景', '内层', '双层'];
  const count = n => Number.isSafeInteger(n) && n >= 0;
  const nonempty = s => typeof s === 'string' && !!s.trim();
  const name = s => s.name || s.file || '未命名结构';
  const xy = (x,y) => '(' + x + ', ' + y + ')';
  const focus = s => xy(s.focus_col,s.focus_row);
  const totals = s => s.cells.length + ' 格 · ' + s.objects.length + ' 个对象';
  const errorText = e => String(e?.message || e || '未返回原因');
  const historyWarning = r => nonempty(r?.history_warning) ? '生成记录警告 · '+r.history_warning.trim() : '';
  const {pid,signature,world_session,width,height} = map;
  const expected = {expected_pid:pid,expected_signature:signature,expected_world_session:world_session};
  const same = r => !!r && r.pid === pid && r.signature === signature && r.world_session === world_session;
  const validMap = m => same(m) && m.width === width && m.height === height &&
    count(width) && width > 0 && count(height) && height > 0 &&
    !!pid && !!signature && !!world_session;
  const valid = () => validMap(map) && current() === true;
  const inside = (x,y) => count(x) && x < width && count(y) && y < height;
  const key = (x,y) => y * width + x;
  const point = o => inside(o?.col,o?.row);

  dialog('本局结构 · 定位与删除', `
    <div id="structure-cleanup">
      <div class="sc-body">
        <div class="sc-browser">
          <div class="sc-row"><strong data-site-count>结构列表</strong>
            <button type="button" class="btn small" data-site-refresh>刷新</button>
          </div>
          <div class="sc-list" aria-label="本局结构"></div>
        </div>
        <div class="sc-detail">
          <div class="sc-row"><strong class="sc-title"></strong><span class="sc-total"></span></div>
          <div class="sc-basis"></div>
          <div class="sc-frame">
            <canvas data-site-main aria-label="结构实占格，点击有色格或附属对象选择结构"></canvas>
          </div>
          <div class="sc-hover"></div>
          <div class="sc-key">
            ${layers.slice(1).map((l,i)=>`<span style="--swatch:${colors[i+1]}">${l} <b data-mask="${i+1}"></b></span>`).join('')}
            <span class="sc-neutral">无关地形</span><span class="sc-corner">未删层</span>
            <span class="sc-dot">附属</span><span class="sc-ring">保留对象</span>
          </div>
        </div>
        <div class="sc-side">
          <div class="sc-row"><strong>本局小地图</strong><span class="sc-other">其他结构</span></div>
          <div class="sc-frame sc-mini"><canvas data-site-mini aria-label="本局地图，点击结构实占格或附属点"></canvas></div>
          <div class="sc-row sc-review"><strong>移除清单</strong><span></span></div>
          <div class="sc-items"></div>
        </div>
      </div>
      <div class="sc-receipt" data-site-receipt role="status" hidden></div>
      <div class="sc-actions">
        <div data-site-status role="status"></div>
        <button type="button" class="btn" data-site-locate>地图定位</button>
        <button type="button" class="btn primary" data-site-preview>预览删除</button>
        <button type="button" class="btn" data-site-confirm hidden>确认删除</button>
        <button type="button" class="btn" data-site-cancel hidden>取消</button>
      </div>
    </div>`);

  const host = document.getElementById('structure-cleanup');
  const q = selector => host.querySelector(selector);
  const part = id => q('[data-site-' + id + ']');
  const list = q('.sc-list'), items = q('.sc-items'), hover = q('.sc-hover');
  const main = part('main'), mini = part('mini'), receipt = part('receipt');
  const preview = part('preview'), confirm = part('confirm'), cancel = part('cancel');
  const sites = new Map(), hits = new Map();
  let base = null, selected = null, review = null, phase = '', generation = 0, needsMap = false;
  let scanWarning = '';
  const alive = ticket => host.isConnected && generation === ticket;
  const locked = () => phase === 'scan' || phase === 'apply';
  const removable = s => s?.ready === true && nonempty(s.token) && !!(s.cells.length || s.objects.length);
  const hint = '点击着色格或附属对象选中结构，重复点击可切换重叠的结构。';

  function status(text, tone = '') {
    const node = part('status');
    node.textContent = scanWarning ? text+'　'+scanWarning : text;
    node.dataset.tone = tone || (scanWarning ? 'warn' : '');
    node.scrollTop = 0;
  }

  function source(s) {
    if (!s.generated) return '';
    if (s.restored === true) return '生成 · 已恢复';
    if (s.persisted === false) return '生成 · 仅本次';
    if (scanWarning) return '生成 · 待核对';
    return s.persisted === true ? '生成 · 已保存' : '本次生成';
  }
  const mapName = s => s.generated ? source(s)+' · '+name(s) : name(s);

  function protection(s) {
    if (!s.generated) return '';
    const keep = [];
    if (count(s.protected_layers) && s.protected_layers) keep.push('已改动的 '+s.protected_layers+' 层');
    if (s.kept_objects.length) keep.push('后来添加的对象');
    return keep.length ? '保留'+keep.join('和') : '';
  }

  function controls() {
    const edit = canEdit() === true;
    const waiting = phase === 'preview';
    list.inert = locked();
    part('refresh').disabled = locked();
    part('locate').disabled = !!phase || !selected || !!review;
    preview.hidden = !!review || waiting || phase === 'apply';
    preview.disabled = !!phase || !removable(selected) || (!edit && !enableEdit);
    preview.textContent = edit || !enableEdit ? '预览删除' : '开启编辑并预览';
    cancel.hidden = !review && !waiting;
    confirm.hidden = !review && phase !== 'apply';
    confirm.disabled = !!phase || !review || !edit;
    confirm.textContent = phase === 'apply' ? '正在删除…' : '确认删除';
    host.dataset.phase = phase || (review ? 'confirm' : 'browse');
  }

  // Bounds affect framing only. Membership is built exclusively from removal points.
  function checkSite(s) {
    if (!count(s?.record_index) || !Array.isArray(s.cells) || !Array.isArray(s.objects) ||
        !Array.isArray(s.kept_objects) || !count(s.kept_layers) ||
        !s.objects.every(point) || !s.kept_objects.every(point)) return false;
    const seen = new Set();
    for (const cell of s.cells) {
      if (!Array.isArray(cell)) return false;
      const [x,y,bits] = cell;
      if (!inside(x,y) || ![1,2,3].includes(bits) || seen.has(key(x,y))) return false;
      seen.add(key(x,y));
    }
    return true;
  }

  function indexSite(s) {
    if (!checkSite(s) || sites.has(s.record_index)) throw new Error('结构坐标或序号异常');
    sites.set(s.record_index,s);
    function add(x,y,mask) {
      const k = key(x,y);
      if (!hits.has(k)) hits.set(k,new Map());
      const entry = hits.get(k);
      entry.set(s,(entry.get(s) || 0) | mask);
    }
    for (const [x,y,bits] of s.cells) add(x,y,bits);
    for (const o of s.objects) add(o.col,o.row,4);
  }

  function crop(s) {
    if (!s) return {x:0,y:0,w:width,h:height};
    let left = width, top = height, right = -1, bottom = -1;
    function include(x,y) {
      if (!inside(x,y)) return;
      left = Math.min(left,x); top = Math.min(top,y);
      right = Math.max(right,x); bottom = Math.max(bottom,y);
    }
    const b = s.bounds;
    if (b && b.width > 0 && b.height > 0) {
      include(b.col,b.row);
      include(b.col+b.width-1,b.row+b.height-1);
    }
    for (const [x,y] of s.cells) include(x,y);
    for (const o of [...s.objects,...s.kept_objects]) include(o.col,o.row);
    if (right < 0) include(s.focus_col,s.focus_row);
    if (right < 0) return crop(null);
    const x = Math.max(0,left-2), y = Math.max(0,top-2);
    return {x,y,w:Math.min(width,right+3)-x,h:Math.min(height,bottom+3)-y};
  }

  const frames = new Map();
  function draw(canvas,box) {
    if (!base) {
      frames.delete(canvas);
      canvas.hidden = true;
      return;
    }
    const local = canvas === main && !!selected;
    const {x,y,w,h} = box;
    frames.set(canvas,box);
    canvas.hidden = false;
    const size = Math.max(1,Math.min(48,Math.floor(1920/w),Math.floor(1200/h)));
    canvas.width = w * size;
    canvas.height = h * size;
    const ctx = canvas.getContext('2d');
    ctx.scale(size,size);
    ctx.translate(-x,-y);
    ctx.imageSmoothingEnabled = false;
    if (!local) {
      ctx.globalAlpha = .6;
      ctx.drawImage(base,0,0,width,height);
      ctx.globalAlpha = 1;
    }
    const gap = local ? .045 : 0;
    function tile(c,r,color) {
      ctx.fillStyle = color;
      ctx.fillRect(c+gap,r+gap,1-2*gap,1-2*gap);
    }
    function marker(c,r,keep) {
      ctx.beginPath();
      ctx.arc(c+.5,r+.5,keep ? .38 : .25,0,Math.PI*2);
      ctx.lineWidth = .095;
      ctx.strokeStyle = keep ? '#96ebae' : '#17232c';
      if (!keep) { ctx.fillStyle = '#fff'; ctx.fill(); }
      ctx.stroke();
    }
    if (local) {
      for (let r=y;r<y+h;r++) for (let c=x;c<x+w;c++) {
        const i = key(c,r), mask = hits.get(i)?.get(selected) & 3;
        const occupied = Number(map.front?.[i] < 65535) | (Number(map.w2?.[i] < 65535) << 1);
        if (!mask && occupied) tile(c,r,'#465561');
        if (mask) tile(c,r,colors[mask]);
        if (mask && (occupied & ~mask)) {
          ctx.fillStyle = '#96ebae';
          ctx.beginPath();
          ctx.moveTo(c+.55,r+.04); ctx.lineTo(c+.96,r+.04); ctx.lineTo(c+.96,r+.45);
          ctx.fill();
        }
        if (!mask && hits.has(i) && !hits.get(i).has(selected)) {
          ctx.strokeStyle = '#b3c2d0'; ctx.lineWidth = .05;
          ctx.strokeRect(c+.1,r+.1,.8,.8);
        }
      }
    } else {
      for (const i of hits.keys()) tile(i%width,Math.floor(i/width),'#a4d5ef');
      if (selected) {
        for (const [c,r,bits] of selected.cells) tile(c,r,colors[bits]);
        for (const o of selected.objects) tile(o.col,o.row,'#fff');
      }
    }
    if (selected) {
      for (const o of selected.objects) marker(o.col,o.row,false);
      for (const o of selected.kept_objects) marker(o.col,o.row,true);
      // 小地图上的定位框只作提示，单个对象或仅可定位的记录也可辨认，不扩大命中区域。
      const {focus_col:c,focus_row:r} = selected;
      if (canvas === mini && selected.generated && inside(c,r)) {
        const unit = Math.max(w/240,h/180,1/size), radius = Math.max(.8,5*unit);
        ctx.beginPath();
        ctx.rect(c+.5-radius,r+.5-radius,2*radius,2*radius);
        ctx.lineWidth = 3*unit; ctx.strokeStyle = '#17232c'; ctx.stroke();
        ctx.lineWidth = 1.4*unit; ctx.strokeStyle = '#ffda88'; ctx.stroke();
      }
    }
  }

  for (const canvas of [main,mini]) {
    function hit(e) {
      const box = frames.get(canvas), rect = canvas.getBoundingClientRect();
      if (!box || !rect.width || !rect.height) return null;
      const dx = Math.floor((e.clientX-rect.left)*box.w/rect.width);
      const dy = Math.floor((e.clientY-rect.top)*box.h/rect.height);
      if (dx<0 || dy<0 || dx>=box.w || dy>=box.h) return null;
      const x = box.x+dx, y = box.y+dy;
      return {x,y,owners:hits.get(key(x,y))};
    }
    canvas.onpointermove = e => {
      const p = hit(e);
      if (!p || locked()) return;
      const {x,y,owners} = p;
      const labels = [];
      owners?.forEach((mask,s) => {
        const kind = [layers[mask&3],mask&4 ? '附属对象' : ''].filter(Boolean).join('、');
        labels.push(mapName(s)+' · '+kind);
      });
      for (const o of selected?.kept_objects || []) {
        if (o.col===x && o.row===y) labels.push('保留 '+o.name);
      }
      canvas.style.cursor = owners ? 'pointer' : 'crosshair';
      hover.textContent = xy(x,y)+'  '+(labels.join(' / ') || '不在移除清单内');
    };
    canvas.onpointerleave = () => { hover.textContent = hint; };
    canvas.onclick = e => {
      const owners = hit(e)?.owners;
      if (locked() || !owners) return;
      const matches = [...owners.keys()];
      choose(matches[(matches.indexOf(selected)+1)%matches.length]);
    };
  }

  function showItems(s) {
    items.replaceChildren();
    if (!s) return;
    function group(label,rows,render,open) {
      const details = document.createElement('details');
      const summary = document.createElement('summary');
      summary.textContent = label+' · '+rows.length;
      details.append(summary);
      items.append(details);
      const fill = () => {
        if (details.open && !summary.nextElementSibling) {
          details.insertAdjacentHTML('beforeend',rows.map(o=>'<div>'+render(o)+'</div>').join(''));
        }
      };
      details.ontoggle = fill;
      details.open = open;
      fill();
    }
    const object = o => `<b>${escape(o.name || o.id)}</b> ${xy(o.col,o.row)}`;
    if (s.objects.length) group('移除对象',s.objects,o=>object(o)+
      (o.serial == null ? '' : ' · #'+escape(o.serial)),true);
    if (s.kept_objects.length) group('保留对象',s.kept_objects,o=>object(o)+
      '<small>'+escape(o.reason)+'</small>',!s.objects.length);
    if (s.cells.length) group('移除格',s.cells,([x,y,bits])=>layers[bits]+' '+xy(x,y),
      !!review && !s.objects.length);
    if (!items.childElementCount) items.textContent = '没有可移除的格或对象';
    items.scrollTop = 0;
  }

  function render() {
    const s = review?.site || selected;
    const title = s ? name(s)+' '+focus(s) : '请选择一个结构';
    q('.sc-title').textContent = q('.sc-title').title = title;
    q('.sc-total').textContent = s ? totals(s) : '';
    const basis = q('.sc-basis');
    const restored = s?.generated && s.restored === true;
    const origin = restored ? '生成记录已恢复'+(s.objects.length ? '，已重新识别 '+s.objects.length+' 个对象' : '') : '';
    const temporary = restored && s.persisted === false ? '仅本次会话有效' : '';
    basis.textContent = s ? [origin,temporary,protection(s),s.basis,s.file,s.note].filter(Boolean).join(' · ') :
      '可从左侧列表或本局地图选择';
    basis.title = basis.textContent;
    basis.scrollTop = 0;
    const counts = [0,0,0,0];
    for (const cell of s?.cells || []) counts[cell[2]]++;
    for (let i=1;i<=3;i++) q('[data-mask="'+i+'"]').textContent = counts[i];
    q('.sc-review strong').textContent = review ? '删除预览' : '移除清单';
    q('.sc-review span').textContent = s ? '保留 '+s.kept_layers+' 层 · '+s.kept_objects.length+' 个对象' : '';
    hover.textContent = hint;
    showItems(s);
    draw(main,crop(s));
    draw(mini,crop(null));
    controls();
  }

  function clear() {
    selected = review = base = null;
    sites.clear();
    hits.clear();
    list.replaceChildren();
    part('count').textContent = '结构列表';
    render();
  }

  function invalidate(text) {
    generation++;
    phase = '';
    clear();
    status(text,'error');
  }

  function choose(s) {
    if (locked()) return;
    if (!valid()) return invalidate('地图或会话已变化，请重新打开。');
    generation++;
    phase = '';
    review = null;
    selected = s;
    list.querySelector('[aria-pressed="true"]')?.setAttribute('aria-pressed','false');
    if (s) {
      const row = list.querySelector('[data-site-index="'+s.record_index+'"]');
      row.setAttribute('aria-pressed','true');
      row.scrollIntoView?.({block:'nearest'});
    }
    render();
    if (!s) status(sites.size ? '请选择要查看的结构。' : '本局没有可查看的结构。');
    else if (!removable(s)) status(s.note || '此结构仅可定位，无法删除。','error');
    else if (!canEdit()) status(enableEdit ? '地图编辑未开启，可开启后预览。' : '请先在主图开启地图编辑。');
    else status('仅操作当前结构。预览后需再次确认。');
  }

  function populate(result,first) {
    if (!Array.isArray(result.sites)) throw new Error('未收到结构列表');
    for (const s of result.sites) indexSite(s);
    base = mapViewport.overview(map,'both',false);
    part('count').textContent = '结构 '+sites.size+' · 空记录 '+(result.empty_count || 0)+
      (result.cleared_count?' · 已清理 '+result.cleared_count:'');
    // 只调整列表顺序，保留原记录序号和地图重叠点的切换顺序。
    const priority = s => !s.generated ? 2 : s.restored === true ? 0 : 1;
    const rows = result.sites.slice().sort((a,b)=>priority(a)-priority(b));
    list.innerHTML = rows.map(s=>{
      const badge = s.generated ? '<span class="sc-source">'+source(s)+'</span>' : '';
      const id = '#'+s.record_index;
      const action = removable(s) ? id : s.generated ? id+' · 仅定位' : '仅定位';
      return `<button type="button" data-site-index="${s.record_index}" aria-pressed="false">
        <span>${badge}<b>${escape(name(s))}</b><span>${escape(focus(s))}</span></span>
        <span><span>${totals(s)}</span><small>${action}</small></span>
      </button>`;
    }).join('') || '<div class="sc-empty">暂无结构</div>';

    // Initial hints are single-use. A refreshed slot can refer to an entirely different room.
    let choice = null;
    if (first) {
      if (initialCell != null) {
        const owners = point(initialCell) && hits.get(key(initialCell.col,initialCell.row));
        if (owners) {
          const candidate = initialIndex == null && owners.size === 1 ? owners.keys().next().value : sites.get(initialIndex);
          if (owners.has(candidate)) choice = candidate;
        }
      } else if (initialIndex != null) choice = sites.get(initialIndex) || null;
      else choice = rows[0] || null;
    }
    phase = '';
    choose(choice);
  }

  async function scan(first = false) {
    if (locked()) return;
    const ticket = ++generation;
    phase = 'scan';
    scanWarning = '';
    clear();
    status(needsMap ? '正在刷新主图…' : '正在读取本局结构…');
    try {
      // A failed map refresh clears the app cache. A retry may only fetch
      // a new map, never issue an edit before all three identity checks pass.
      if (needsMap) {
        const next = await refresh();
        if (!alive(ticket)) return;
        if (!next) throw new Error('主图刷新失败');
        if (!validMap(next) || !current()) return invalidate('主图已切换，请重新打开。');
        map = next;
        needsMap = false;
        status('正在重新扫描本局结构…');
      }
      if (!valid()) return invalidate('地图或会话已变化，请重新打开。');
      const result = await invoke('scan_structure_sites',{...expected});
      if (!alive(ticket)) return;
      scanWarning = historyWarning(result);
      if (!valid()) return invalidate('地图已变化，请重新打开。');
      if (result?.ok !== true) throw new Error(result?.error || '扫描失败');
      if (!same(result)) return invalidate('扫描结果已过期，请刷新。');
      populate(result,first);
    } catch (e) {
      if (alive(ticket)) invalidate(errorText(e)+'，请刷新重试。');
    }
  }

  list.onclick = e => {
    const row = e.target.closest('[data-site-index]');
    if (row && !locked()) choose(sites.get(Number(row.dataset.siteIndex)));
  };
  part('refresh').onclick = () => scan();
  part('locate').onclick = () => {
    if (phase || review || !selected) return;
    if (!valid()) return invalidate('地图已变化，请重新打开。');
    const s = selected;
    generation++;
    (host.closest('.dialog-overlay') || host.closest('.dialog') || host).remove();
    locate(s.generated ? {...s,name:mapName(s)} : s);
  };
  cancel.onclick = () => {
    if (phase !== 'preview' && !review) return;
    choose(selected);
    if (selected) status('已取消，未提交删除。');
  };

  // Accept reordering, but never let a changed plan reuse an already displayed token.
  function plan(s) {
    const sorted = rows => rows.map(r=>JSON.stringify(r)).sort();
    return JSON.stringify([s.record_index,s.token,s.name,s.file,s.focus_col,s.focus_row,
      sorted(s.cells),sorted(s.objects.map(o=>[o.id,o.col,o.row,o.serial])),
      sorted(s.kept_objects.map(o=>[o.id,o.col,o.row])),s.kept_layers]);
  }

  preview.onclick = async () => {
    if (phase || review || !removable(selected)) return;
    if (!valid()) return invalidate('地图已变化，请重新打开。');
    const ticket = ++generation, s = selected, stamp = plan(s);
    phase = 'preview';
    controls();
    try {
      if (!canEdit()) {
        status('正在开启地图编辑…');
        const enabled = await enableEdit?.();
        if (!alive(ticket)) return;
        if (!valid()) return invalidate('地图已变化，请重新打开。');
        if (enabled !== true || !canEdit()) throw new Error('未开启地图编辑');
      }
      status('正在核对移除格和附属对象…');
      const expires = Date.now() + 120000;
      const result = await invoke('preview_structure_removal',{
        ...expected,record_index:s.record_index,token:s.token
      });
      if (!alive(ticket)) return;
      if (!valid()) return invalidate('地图已变化，请重新打开。');
      if (result?.ok !== true) throw new Error(result?.error || '未收到预览');
      if (!same(result) || !checkSite(result.site) || !removable(result.site) ||
          result.site.token !== s.token || result.site.record_index !== s.record_index ||
          plan(result.site) !== stamp || !nonempty(result.confirmation)) {
        return invalidate('预览与扫描记录不一致，请刷新后重新选择。');
      }
      if (!canEdit()) throw new Error('地图编辑已关闭');
      if(Date.now()>=expires) throw new Error('预览已过期，请重新预览');
      // 旧预览可能只返回移除清单，继续显示扫描时取得的记录状态。
      review = {site:{...s,...result.site},stamp,confirmation:result.confirmation,expires};
      phase = '';
      render();
      const layers = s.cells.reduce((n,c)=>n+(c[2]===3 ? 2 : 1),0);
      status(s.generated ? ['将移除「'+name(s)+'」生成的 '+s.cells.length+' 格、'+s.objects.length+
        ' 个对象，还原 '+(review.site.restored_layers||0)+' 层原地形',protection(review.site),'请核对清单。'].filter(Boolean).join('。') :
        '将删除「'+name(s)+'」'+s.cells.length+' 格（'+layers+' 层）及 '+s.objects.length+' 个对象。请核对清单。','warn');
    } catch (e) {
      if (!alive(ticket)) return;
      phase = '';
      review = null;
      controls();
      status('无法预览，'+errorText(e)+'。未提交删除。','error');
    }
  };

  function report(s,result,verified,submitted) {
    const warning = historyWarning(result);
    const values = [[result?.deleted_cells,'格'],[result?.deleted_layers,'层'],[result?.deleted_objects,'个对象']];
    const actual = values.filter(([v])=>count(v)).map(([v,u])=>v+' '+u);
    const partial = result?.ok === false && submitted && !result.unknown;
    const label = verified ? '删除成功' : partial ? '部分完成，需核对' : submitted ? '删除结果未核验' : '删除失败';
    const text = [label,warning,name(s)+' '+focus(s),
      actual.length ? '实际移除 '+actual.join(' · ') : '',
      verified ? '' : result?.error || '未收到完整回执'
    ].filter(Boolean).join('　');
    if (!host.isConnected) return toast(text);
    receipt.hidden = false;
    receipt.dataset.tone = !verified ? 'error' : warning ? 'warn' : 'ok';
    receipt.textContent = text;
    receipt.scrollTop = 0;
  }

  confirm.onclick = async e => {
    if (phase || !review || !selected || !host.isConnected || e.detail>1) return;
    const s = selected;
    if (!valid() || !removable(s) || !removable(review.site) ||
        plan(s) !== review.stamp || plan(review.site) !== review.stamp) {
      return invalidate('地图或预览已过期，请刷新后重新选择。');
    }
    if (!canEdit()) {
      choose(s);
      return status('编辑已关闭，请重新预览。','error');
    }
    if(Date.now()>=review.expires){
      choose(s);
      return status('预览已过期，未执行删除。请重新预览。','error');
    }
    const {confirmation} = review;
    const ticket = ++generation;
    review = null;
    phase = 'apply';
    controls();
    status('正在删除并核验，请稍候…');
    let result;
    try {
      result = await invoke('apply_structure_removal',{
        ...expected,record_index:s.record_index,token:s.token,confirmation
      });
    } catch (e) {
      // A transport error does not prove that nothing was submitted. Never retry a write.
      result = {ok:false,error:errorText(e),unknown:true};
    }
    if (ticket !== generation) return;
    const mismatch = ['pid','signature','world_session'].some(k=>result?.[k] != null && result[k] !== map[k]);
    if (!valid() || mismatch || (result?.ok === true && !same(result))) {
      if (host.isConnected) invalidate('回执已过期，删除结果未知，请重新打开核对。'+historyWarning(result));
      return;
    }
    const verified = result?.ok === true && result.verified === true &&
      result.deleted_cells === s.cells.length && result.deleted_objects === s.objects.length &&
      result.deleted_layers === s.cells.reduce((n,c)=>n+(c[2]===3 ? 2 : 1),0);
    const submitted = result?.ok === true || result?.submitted === true || result?.unknown === true ||
      result?.deleted_cells > 0 || result?.deleted_objects > 0 || result?.deleted_layers > 0;
    report(s,result,verified,submitted);
    if (!host.isConnected) {
      if (submitted) {
        try {
          if (!await refresh()) toast('主图未刷新，请手动刷新。');
        } catch { toast('主图未刷新，请手动刷新。'); }
      }
      return;
    }
    phase = '';
    if (submitted) {
      needsMap = true;
      await scan();
    } else {
      choose(s);
      status('未确认删除成功，请刷新核对后再预览。','error');
    }
  };

  await scan(true);
};
