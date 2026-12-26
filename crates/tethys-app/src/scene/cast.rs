//! Quem tem cena própria no convene, onde ela está e como enquadrá-la.
//!
//! A tabela é escrita à mão porque o campo `Luckdraw` da fonte erra: ele aponta várias pessoas para a cena
//! de outra (Iuno e Verina para a do Jiyan, Camellya para a da Changli). Cada linha daqui foi aberta e
//! conferida. Quem não está na lista (4★, Rover e alguns 5★) não tem cena publicada: a ficha fica com o
//! fundo de sempre.
//!
//! Alguém novo: ache a pasta em `UiLuckdraw/Spine/Character`, abra a cena, confirme que é a pessoa certa e
//! anote o meio do rosto e a altura que mostra a pessoa inteira com uma folga em cima.

/// Uma cena. `face` e `tall` estão na medida da própria cena (y para cima), que muda de uma para outra.
pub struct Role {
    pub id: u32,
    /// Pasta e nome dos arquivos, sem a extensão.
    pub file: &'static str,
    /// O meio do rosto (ou do corpo, em quem está de cabeça para baixo).
    pub face: (f32, f32),
    /// Altura de cena que enche a tela.
    pub tall: f32,
}

impl Role {
    /// Onde a pasta dela fica na fonte.
    pub fn dir(&self) -> &'static str {
        if self.id & PORTRAIT != 0 { "Common/Spine/Portraits/" } else { "UiLuckdraw/Spine/Character/" }
    }
}

pub fn role(id: u32) -> Option<&'static Role> {
    let list: &[Role] = if id & PORTRAIT != 0 { &PORTRAITS } else { &ROLES };
    list.binary_search_by_key(&id, |r| r.id).ok().map(|i| &list[i])
}

/// Marca, no id, que a cena é o retrato vivo e não a do convene.
pub const PORTRAIT: u32 = 1 << 30;

/// Retratos vivos: a figura que se mexe na tela de equipe do jogo, sem cenário. É o que há de quem é 5★ e
/// não tem cena do convene publicada. O nome da pasta vem de `Skins[0].FormationSpineAtlas`, no detalhe do
/// personagem. A Lucielle (1513) está no detalhe, mas os arquivos dela ainda não existem na fonte.
static PORTRAITS: [Role; 6] = [
    r(PORTRAIT | 1104, "Portraits_Lingyang/Portraits_Lingyang", 260.0, 750.0, 2400.0),
    r(PORTRAIT | 1203, "Portraits_Anke/Portraits_Anke", -15.0, 1820.0, 4200.0),
    r(PORTRAIT | 1213, "Portraits_Anna/Portraits_Anna", 0.0, 1680.0, 5600.0),
    r(PORTRAIT | 1301, "Portraits_Kakaluo/Portraits_Kakaluo", -170.0, 1560.0, 5200.0),
    r(PORTRAIT | 1405, "Portraits_Jianxin/Portraits_Jianxin", 0.0, 850.0, 2500.0),
    r(PORTRAIT | 1503, "Portraits_Weilinai/Portraits_Weilinai", 30.0, 880.0, 2500.0),
];

const fn r(id: u32, file: &'static str, x: f32, y: f32, tall: f32) -> Role {
    Role { id, file, face: (x, y), tall }
}

/// Em ordem de id.
static ROLES: [Role; 40] = [
    r(1105, "C_ZheZhi_01/c_zhezhi_01", 70.0, 5200.0, 6200.0),
    r(1107, "C_KeLaiTa_01/c_kelaita_1", 90.0, 1450.0, 2700.0),
    r(1108, "C_FeiXue_01/c_feixue_1", 0.0, 1120.0, 5200.0),
    r(1109, "C_LuoSeLa_01/c_luosela_01", 0.0, 1090.0, 5200.0),
    r(1110, "C_SuiSui_01/c_suisui_01", -40.0, 1400.0, 5400.0),
    r(1205, "C_ChangLi_01/c_changli_1", -25.0, 280.0, 1150.0),
    r(1206, "C_BuLanTe_01/c_bulante_1", -20.0, 1110.0, 3000.0),
    r(1207, "C_LuPa_01/c_lupa_1", -170.0, 520.0, 2600.0),
    r(1208, "C_JiaBeiLiNa_1/c_jiabeilina_1", 75.0, 1520.0, 4400.0),
    r(1209, "C_MoNing_1/c_moning_1", 130.0, 700.0, 4200.0),
    r(1210, "C_AiMiSi_1/c_aimisi_1", 560.0, 1570.0, 8000.0),
    r(1211, "C_DaNiYa_01/c_daniya_1", 50.0, 1030.0, 4800.0),
    r(1212, "C_JingRan_01/c_jingran_1", 90.0, 1650.0, 5400.0),
    r(1302, "C_YinLin_01/c_yinlin_1", -110.0, 815.0, 2700.0),
    r(1304, "C_JinXi_1/c_jinxi_1", -70.0, 4250.0, 5067.0),
    r(1305, "C_XiangLiYao_01/c_xiangliyao_1", 80.0, 930.0, 2700.0),
    r(1306, "C_AoGuSiTa_01/c_augusta_1", -120.0, 565.0, 2500.0),
    r(1308, "C_Rebecca_1/c_rebecca_1", -300.0, -160.0, 4600.0),
    r(1311, "C_Xin_01/c_xin_01", -540.0, 1210.0, 6800.0),
    r(1312, "C_SuoMing_01/c_suoming_01", -20.0, 930.0, 3000.0),
    r(1404, "C_JiYan_01/c_jiyan_1", -35.0, 790.0, 2700.0),
    r(1407, "C_XiaKong_01/c_xiakong_1", -55.0, 255.0, 1250.0),
    r(1409, "C_KaTiXiYa_01/c_katixiya_1", 525.0, 720.0, 3300.0),
    r(1410, "C_YouNuo_01/c_younuo_1", 215.0, 1050.0, 2900.0),
    r(1411, "C_QiuYuan_1/c_qiuyuan_1", -145.0, 690.0, 2900.0),
    r(1412, "C_XiGeLiKa_1/c_xigelika_1", -170.0, 760.0, 2800.0),
    r(1413, "C_QingXiao_1/c_qingxiao_1", -190.0, 1180.0, 5400.0),
    r(1505, "C_ShouAnRen_01/c_shouanren_1", -310.0, 980.0, 2900.0),
    r(1506, "C_FeiBi_01/c_feibi_1", -170.0, 1265.0, 2500.0),
    r(1507, "C_ZanNi_01/c_zanni_1", 65.0, 1000.0, 2800.0),
    r(1508, "C_QianXiao_1/c_qianxiao_1", 90.0, 650.0, 5800.0),
    r(1509, "C_LinNai_1/c_linnai_1", 0.0, 1060.0, 6900.0),
    r(1510, "C_LuHesi_1/c_luhesi_1", -20.0, 615.0, 2700.0),
    r(1511, "C_Lucy_1/c_lucy_1", 140.0, 780.0, 6000.0),
    r(1512, "C_LiLi_01/c_lili_1", 118.0, 105.0, 1100.0),
    r(1603, "C_Chun_01/c_chun_1", 120.0, 250.0, 2700.0),
    r(1606, "C_LuoKeKe_01/c_luokeke_1", 275.0, 700.0, 3000.0),
    r(1607, "C_KanTeLeiLa_01/c_kanteleila_1", -140.0, 670.0, 2900.0),
    r(1608, "C_FuLuoLuo_01/c_fuluoluo_1", -50.0, 600.0, 2700.0),
    r(1610, "C_XuanLing_1/c_xuanling_1", 200.0, 1350.0, 6000.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tabela_esta_em_ordem_e_ninguem_divide_cena() {
        assert!(ROLES.windows(2).all(|w| w[0].id < w[1].id));
        let files: std::collections::HashSet<_> = ROLES.iter().map(|r| r.file).collect();
        assert_eq!(files.len(), ROLES.len(), "duas pessoas com a mesma cena: uma delas está errada");
        assert!(role(1304).is_some_and(|r| r.file.contains("JinXi")) && role(1503).is_none());
    }

    #[test]
    fn retrato_so_de_quem_nao_tem_cena() {
        assert!(PORTRAITS.windows(2).all(|w| w[0].id < w[1].id));
        assert!(PORTRAITS.iter().all(|p| p.id & PORTRAIT != 0 && role(p.id ^ PORTRAIT).is_none()));
        assert!(role(PORTRAIT | 1213).is_some_and(|r| r.dir().contains("Portraits") && r.file.contains("Anna")));
    }
}
