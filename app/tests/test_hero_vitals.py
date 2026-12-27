"""Offline UI: authenticated hero details, group restoration and a custom satiety limit."""
import json
import unittest
from playwright.sync_api import expect, sync_playwright
from test_live_data import fixtures, INIT, CHROME, APP
from test_vital_session import CTX, REPLIES

class Heroes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME, headless=True)
        cls.addClassCleanup(cls.browser.close)

    def open_hero(self, stale=False):
        f=fixtures()
        roster=f['read_dwarves']
        roster.update(CTX, skipped=0, count=13)
        members=roster['dwarves']
        members[:]=[dict(members[0],index=i,address=hex(0x10000+i*128),name='居民'+str(i),hp=3.5,satiety=1,max_satiety=10)
            for i in range(13)]
        d=members[12]
        d.update(name='天才发明家：矮迪生',hp=70,max_hp=70,satiety=8,hero=dict(id='hero_barry',title='天才发明家：矮迪生',serial=286381))
        members[11].update(name='大地女神',hp=20,max_hp=20,max_satiety=20,satiety=12,hero=dict(id='hero_girl_nature',title='大地女神',serial=222))
        for member in members:
            member['native_name']=member['name']
        p=self.browser.new_page(offline=True,viewport=dict(width=1280,height=760))
        self.addCleanup(p.close)
        self.errors=[]
        p.on('pageerror',lambda e:self.errors.append(str(e)))
        marker="    if (name==='get_tech_node_detail'"
        details="""
        if (name==='read_dwarf_equipment'||name==='read_dwarf_skills'||name==='get_dwarf_backpack'){
          const list=__F.read_dwarves;
          const d=list.dwarves.find(r=>r.address===args.address||r.index===args.idx);
          const hero=d.hero&&{...d.hero,serial:d.hero.serial+(window.staleHero?1:0)};
          return Promise.resolve({...__F[name],pid:list.pid,world_session:list.world_session,
            idx:d.index,address:d.address,native_name:d.name,hero,gender:d.gender});
        }
        """
        init=INIT.replace(marker,details+REPLIES.replace("d.max_hp:10","d.max_hp:d.max_satiety")+marker)
        p.add_init_script(init.replace("FIXTURE",json.dumps(f,ensure_ascii=False)))
        p.goto((APP/'dist/index.html').as_uri()+'?page=creatures')
        expect(p.locator('[data-dwarf]')).to_have_count(13)
        p.evaluate("v=>window.staleHero=v",stale)
        p.locator('tr[data-dwarf="12"]').click()
        return p

    def test_group_restore_and_one_resident(self):
        p=self.open_hero()
        q=p.locator
        action=lambda name:q('[data-action="'+name+'"]').first
        expect(q('tr[data-dwarf="12"]')).to_contain_text('矮迪生')
        expect(q('tr[data-dwarf="12"]')).to_contain_text('英雄')
        expect(q('tr[data-dwarf="11"]')).to_contain_text('12.0 / 20')
        expect(q('[data-skill-id="miner"]').first).to_be_visible()
        action('edit-dwarf').click()
        q('[data-vital="hp"]').fill('60')
        q('[data-vital="sat"]').fill('7')
        action('edit-dwarf-confirm').click()
        expect(q('tr[data-dwarf="12"]')).to_contain_text('60.0 / 70.0')
        action('heal').click()
        expect(q('tr[data-dwarf="12"]')).to_contain_text('70.0 / 70.0')
        expect(q('tr[data-dwarf="0"]')).to_contain_text('10.0 / 10.0')
        action('feed').click()
        expect(q('tr[data-dwarf="12"]')).to_contain_text('10.0 / 10')
        expect(q('tr[data-dwarf="11"]')).to_contain_text('20.0 / 20')
        self.assertEqual(p.evaluate("__callArgs.filter(a=>a.name==='heal_all_dwarves').map(a=>a.args.mode)"),['hp','sat'])
        self.assertEqual(p.evaluate("__callArgs.filter(a=>a.name==='write_dwarf_fields').map(a=>a.args.index)"),[12])
        self.assertEqual(self.errors,[])

    def test_detail_with_prior_serial_is_rejected(self):
        p=self.open_hero(stale=True)
        expect(p.locator('[role="status"][title*="矮人身份已变化"]').first).to_be_visible()
        expect(p.locator('[data-retry-detail="skills"]')).to_be_visible()
        expect(p.locator('[data-skill-id="miner"]')).to_have_count(0)
        self.assertEqual(self.errors,[])

if __name__=='__main__':
    unittest.main()
