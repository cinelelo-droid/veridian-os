//! w25-heal-mechanical -- mass-heal lane bookkeeping pin.
//!
//! Heals the two mechanical ambient classes cataloged in
//! `docs/tracku/AMBIENT_RED.md` at wave1/integration tip
//! `b1cec22c6`: `merge-base-drift` (frozen MERGE_BASE / BASE_SHA
//! consts and merge_base()/"HEAD" window shas re-anchored to the
//! live merge-base, the lane side kept) and
//! `armed-literal-superseded` (pin needles naming a stale
//! limit:/base:/demand/band literal re-aimed to the live armed
//! value, heal comment chained). Test-file-only heals; every
//! deferred row carries a reason in `HEAL_MECHANICAL_LOG.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const LOG_DOC: &str = "docs/tracku/HEAL_MECHANICAL_LOG.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_heal_mechanical.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-heal-mechanical.cmd.txt";

    /// Every catalog row whose mechanical heal was applied and
    /// went green -- each appears in HEAL_MECHANICAL_LOG.md with
    /// its old -> live values.
    const HEALED: &[u32] = &[
        751, 777, 782, 793, 797, 798, 801, 810, 822, 836, 846, 850, 889, 927, 928, 931, 934, 937,
        939, 941, 946, 957, 960, 964, 967, 970, 972, 974, 979, 982, 986, 1240, 1241, 1299, 1312,
        1313, 1320, 1321, 1325, 1327, 1328, 1330, 1336, 1337, 1338, 1341, 1342, 1345, 1346, 1347,
        1348, 1349, 1350, 1351, 1352, 1358, 1359, 1360, 1361, 1362, 1363, 1364, 1365, 1370, 1371,
        1376, 1378, 1383, 1385, 1386, 1388, 1389, 1390, 1392, 1394, 1397, 1401, 1403, 1404, 1412,
        1413, 1414, 1418, 1419, 1420, 1421, 1424, 1427, 1428, 1429, 1430, 1432, 1433, 1434, 1436,
        1437, 1439, 1451, 1452, 1456, 1457, 1458, 1459, 1462, 1466, 1467, 1470, 1474, 1475, 1596,
        1600, 1603, 1608, 1630, 1649, 1651, 1652, 1654, 1655, 1656, 1657, 1659, 1661, 1662, 1664,
        1665, 1666, 1667, 1668, 1670, 1671, 1672, 1673, 1675, 1676, 1677, 1678, 1679, 1680, 1681,
        1683, 1684, 1685, 1686, 1687, 1688, 1689, 1690, 1691, 1692, 1693, 1694, 1695, 1696, 1697,
        1698, 1699, 1701, 1702, 1703, 1704, 1705, 1707, 1708, 1709, 1710, 1711, 1712, 1713, 1714,
        1715, 1716, 1717, 1718, 1719, 1720, 1721, 1722, 1723,
    ];
    /// Rows deferred with a reason (catalog-stale /
    /// non-mechanical / pin-wrong residual).
    const DEFERRED: &[u32] = &[
        719, 720, 724, 745, 759, 761, 762, 764, 766, 767, 776, 780, 781, 783, 785, 786, 788, 790,
        802, 805, 808, 818, 821, 824, 826, 828, 830, 831, 832, 834, 837, 839, 849, 853, 879, 886,
        887, 894, 900, 918, 920, 923, 926, 929, 933, 935, 936, 938, 944, 945, 947, 948, 949, 951,
        952, 953, 954, 956, 959, 961, 965, 966, 973, 977, 978, 983, 989, 990, 997, 998, 999, 1000,
        1001, 1231, 1232, 1235, 1236, 1243, 1244, 1252, 1257, 1258, 1261, 1289, 1294, 1303, 1323,
        1331, 1340, 1344, 1369, 1375, 1377, 1379, 1380, 1381, 1382, 1384, 1387, 1391, 1395, 1398,
        1399, 1415, 1416, 1422, 1425, 1440, 1441, 1442, 1448, 1449, 1463, 1469, 1471, 1476, 1532,
        1543, 1586, 1629, 1653, 1658, 1660, 1663, 1674, 1682, 1700, 1706,
    ];

    #[test]
    fn heal_log_covers_the_catalog() {
        let t = read_anchor(LOG_DOC);
        assert!(t.is_ascii(), "heal log not US-ASCII");
        assert!(t.contains("| w25-heal-mechanical |"));
        assert_eq!(HEALED.len() + DEFERRED.len(), 307);
        let mut seen = std::collections::BTreeSet::new();
        for row in HEALED.iter().chain(DEFERRED.iter()) {
            assert!(seen.insert(*row), "dup row {row}");
            assert!(
                t.contains(&format!("| {} |", row)),
                "catalog row {row} absent from the heal log"
            );
        }
    }

    #[test]
    fn touched_files_are_test_surface_only() {
        // Every healed needle lands inside an r_*.rs file under
        // kernel/tests/r01a-host/src -- zero production bytes.
        let t = read_anchor(LOG_DOC);
        for l in t.lines().filter(|l| l.contains("| healed-green")) {
            let f = l.split('|').nth(2).unwrap().trim();
            assert!(
                (f.starts_with("r") || f == "lib.rs") && f.ends_with(".rs"),
                "healed file {f} outside the r_*.rs test surface"
            );
        }
    }

    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        let last = tracker.lines().rfind(|l| l.starts_with("| ")).unwrap();
        assert!(
            last.starts_with("| w25-heal-mechanical |") || crate::successor_admits(last),
            "END row does not admit this lane"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("pub mod r_w25_heal_mechanical;"),
            "END decl absent"
        );
        assert!(
            lib.contains("\"r_w25_heal_mechanical\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| w25-heal-mechanical |\""),
            "ROWS admit absent"
        );
        let gi = read_anchor(".gitignore");
        assert!(
            gi.contains("w25-heal-mechanical"),
            "gitignore negations absent"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(SELF_RS).is_file());
        assert!(read_anchor(SELF_RS).is_ascii());
    }
}
