// Display only observed failures. A process handle, a loaded world and a
// successful read of a particular module are three different conditions.
window.CTWConnectionPanel=({escape:esc,icon,gotoBtn,refresh,diagnose})=>{
  const messages={
    checking:['正在检查游戏连接','正在查找 CraftWorld.exe 并确认游戏版本。','可以先查看离线存档。'],
    not_running:['未找到游戏进程','没有检测到 CraftWorld.exe。','启动《打造世界》并进入存档地图。工具会自动重新连接。'],
    module_pending:['游戏进程正在准备','已检测到游戏进程，但还读不到主模块。','等游戏启动完成后重试。如果一直失败，请检查游戏和工具的运行权限是否一致。'],
    permission:['没有权限读取游戏进程','Windows 拒绝了工具访问游戏进程的请求。','请让工具和游戏以相同的权限运行，再重新连接。'],
    process_open:['无法打开游戏进程','已检测到游戏，但系统未能打开该进程。','确认游戏仍在运行，等启动或重启完成后再试。可展开下方详情查看系统原因。'],
    attach_failed:['连接游戏失败','未能确认当前游戏进程。','确认游戏正常运行，重新连接或查看连接诊断。'],
    bridge:['无法连接桌面服务','工具没有收到桌面端的有效回复。','请从工具程序启动。若已在工具中，请重试或重新打开工具。'],
    timeout:['游戏连接检查超时','桌面端没有在预期时间内返回状态。','请确认游戏可以响应，再重新连接。'],
    unrecognized:['未识别当前游戏版本','已检测到游戏，但此版本的实时编辑尚未确认。','如刚更新过游戏，请重新启动游戏。也可以查看更新中心或使用离线存档。'],
    read_only:['当前游戏版本仅支持读取','当前版本不支持直接修改本局数据。','仍可查看数据或编辑存档副本。请在更新中心查看版本信息。'],
    world_pending:['等待进入存档地图','已连接游戏，尚未读到可以操作的世界。','请载入存档并等待地图出现。进入世界后会自动重新读取。'],
    world_unavailable:['未能读取当前地图','已找到游戏进程，地图数据暂时无法确认。','如果正在切换存档，请等地图加载完成后再试。若持续失败，请核对游戏版本。'],
    partial:['部分数据读取失败','未能读取下列项目。','已读到的数据仍可查看。请确认地图已加载，再重新读取。'],
    unavailable:['暂时读不到本局数据','已连接游戏，当前读数均不可用。','请先进入存档地图。若已在地图中，请重新读取并查看连接诊断。']
  };
  const names={gold:'金币',basics:'基础数值',dwarves:'矮人',tech:'科技树',time:'游戏时间',map:'地图',items:'库存',itemLocks:'物品锁定',pets:'宠物',
    magic:'法术',portals:'魔法门',shop:'商店',hidden:'隐藏资源',creatures:'生物',entities:'特殊实体',patches:'常驻效果',quick:'常用物资',locks:'时间锁定'};
  function cause(status){
    if(status.issue&&messages[status.issue])return status.issue;
    if(!status.connected){
      const raw=status.reason||'';
      if(/未找到进程|游戏已关闭|游戏未运行|not (?:running|found)/i.test(raw))return 'not_running';
      if(/拒绝访问|权限不足|os error 5\b|access (?:is )?denied/i.test(raw))return 'permission';
      if(/主模块|模块基址/.test(raw))return 'module_pending';
      if(/OpenProcess/i.test(raw))return 'process_open';
      if(/桌面外壳|桌面软件|未在桌面|IPC|invoke|bridge/i.test(raw))return 'bridge';
      return 'attach_failed';
    }
    if(status.read_only_build)return status.build?'read_only':'unrecognized';
    return '';
  }
  function issues(resources,keys){
    return [...new Set(keys)].filter(Boolean).flatMap(k=>{
      const r=resources[k];
      if(!r)return [];
      const v=r.value;
      const problem=r.failed||v?.ok===false||v?.skipped>0&&k==='dwarves';
      if(!problem)return [];
      const why=r.error||v?.error||v?.warning||(Array.isArray(v?.errors)?v.errors.filter(Boolean).join('、'):'');
      return [[names[k]||'本局数据',why||'当前读数不完整']];
    });
  }
  let retrying=false;
  function paint({status,resources,page,view,active,report}){
    const main=document.getElementById('main');
    if(!main)return;
    const home=page==='overview',diag=page==='tools'&&view==='diagnostics';
    // File-backed pages explain their offline mode next to the editor.
    // A second banner must not displace save controls in small windows.
    const localPage=page==='items'&&['tech','recipes','quick','dismantle'].includes(view);
    const ignore=page==='saves'||page==='features'||(page==='tools'&&!diag)||
      localPage&&(!status.connected||status.issue==='world_pending');
    let root=main.querySelector('#connection-alert');
    const relevant=home?['gold','basics','time','dwarves','tech','map']:
      page==='items'?view==='tech'?['tech']:view==='shop'?['shop']:view==='hidden'?['hidden']:view==='quick'?['quick']:[active,'items','itemLocks']:
      page==='map'?['map',active]:page==='basics'?['basics','time']:page==='magic'?['magic',active]:
      page==='world'&&!view?['patches']:[active];
    const failed=issues(resources,relevant);
    let kind=cause(status);
    if(!kind&&diag&&report?.ok===false){
      kind='partial';
      for(const row of report.doctor?.checks||[])if(row.state!=='ok')failed.push([row.label,row.detail||'未读到']);
      if(report.error)failed.push(['连接检查',report.error]);
    }
    if(!kind&&failed.length){
      const anyRead=['gold','basics','time','dwarves','tech'].some(k=>resources[k].value?.ok);
      kind=home&&!anyRead&&failed.length>=3?'unavailable':'partial';
    }
    const versionOnly=kind==='unrecognized'||kind==='read_only';
    const full=home&&((!status.connected&&!!kind)||kind==='world_pending'||kind==='unavailable');
    main.classList.toggle('cn-wait',full);
    if(ignore||!kind||(kind==='checking'&&!home)||(!diag&&kind==='read_only')){
      root?.remove();return;
    }
    const [title,reason,tip]=messages[kind];
    const technical=kind==='partial'||kind==='unavailable'?'':status.reason;
    const detail=[...(technical&&kind!=='checking'&&kind!=='read_only'?[['连接',technical]]:[]),...failed];
    const labels=failed.map(v=>v[0]).join('、');
    const why=labels?reason+' '+labels:reason;
    const mode=full?'cn-large':diag?'cn-diagnosis':'cn-strip';
    if(!root){
      root=document.createElement('section');
      root.id='connection-alert';
      root.setAttribute('aria-labelledby','cn-title');
      root.dataset.noLoadingNormalize='yes';
      const after=main.querySelector('.secondary-nav')||main.querySelector('.page-heading');
      if(after)after.after(root);else main.prepend(root);
    }
    const stamp=JSON.stringify([kind,mode,why,detail,status.pid,status.build,diag]);
    if(root.stamp!==stamp){
      const opened=root.querySelector('details')?.open;
      root.stamp=stamp;
      root.className='panel '+mode;
      root.dataset.issue=kind;
      const details=detail.length?'<details'+(opened?' open':'')+'><summary>查看读取详情</summary>'+
        detail.map(([key,value])=>'<div><b>'+esc(key)+'</b><span>'+esc(value)+'</span></div>').join('')+'</details>':'';
      const retry=status.connected?'重新读取':'重新连接';
      const info=[status.pid?'PID '+status.pid:'',status.build?'Steam '+status.build:''].filter(Boolean).join(' · ');
      root.innerHTML='<div class="cn-header"><span class="cn-mark">'+icon(versionOnly?'shield':status.connected?'map':'refresh')+'</span>'+
        '<div class="cn-copy"><h2 role="status" id="cn-title">'+esc(title)+'</h2>'+
        '<p>'+esc(why)+'</p>'+(full||diag?'<p>'+esc(tip)+'</p>':'')+
        (info&&(full||diag)?'<small>'+esc(info)+'</small>':'')+'</div>'+
        '<div class="cn-actions">'+(kind==='checking'?'':'<button type="button" class="btn soft" data-connection-retry data-label="'+retry+'">'+icon('refresh')+'<span>'+retry+'</span></button>')+
        (!diag?gotoBtn('连接诊断','tools','diagnostics','','shield'):'')+
        (versionOnly?gotoBtn('更新中心','tools','updates','','download'):full?gotoBtn('离线存档','saves','','','backup'):'')+
        '</div></div>'+details;
    }
    const retry=root.querySelector('[data-connection-retry]');
    if(retry){
      retry.disabled=retrying;
      const label=retrying?'正在重试…':retry.dataset.label;
      if(retry.lastElementChild.textContent!==label)retry.lastElementChild.textContent=label;
    }
  }
  window.addEventListener('click',async e=>{
    const button=e.target.closest('[data-connection-retry]');
    if(!button)return;
    e.preventDefault();e.stopImmediatePropagation();
    if(retrying||button.disabled)return;
    retrying=true;button.disabled=true;
    button.lastElementChild.textContent='正在重试…';
    try{await refresh();}
    finally{
      retrying=false;
      const retry=document.querySelector('[data-connection-retry]');
      if(retry){retry.disabled=false;retry.lastElementChild.textContent=retry.dataset.label;}
      if(document.getElementById('diagnostic-summary'))diagnose();
    }
  },true);
  return {paint,cause};
};
