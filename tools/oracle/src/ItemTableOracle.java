// Oracle: every registered Beta 1.7.3 item (blocks included), its table values and its behaviour as a tool.
// Prints one JSON line per item ID. Class uu (blocks) must load before gm (items).
// It lives in the default package, so it can call the obfuscated protected members directly.
public class ItemTableOracle {
    static String num(float f) { return Integer.toString(Float.floatToIntBits(f)); }

    public static void main(String[] args) throws Exception {
        Class.forName("uu");
        for (int id = 1; id < gm.c.length; id++) {
            gm it = gm.c[id];
            if (it == null) continue;
            iz one = new iz(id, 1, 0);
            StringBuilder b = new StringBuilder("{\"id\":" + id);
            b.append(",\"key\":\"").append(it.a()).append('"');
            b.append(",\"maxStack\":").append(it.d()).append(",\"maxDamage\":").append(it.f());
            b.append(",\"subtypes\":").append(it.e()).append(",\"repairable\":").append(it.g());
            b.append(",\"full3d\":").append(it.b()).append(",\"flipped\":").append(it.c());
            b.append(",\"container\":").append(it.i() == null ? 0 : it.i().bf);
            b.append(",\"damageVsEntity\":").append(it.a((sn) null));
            StringBuilder keys = new StringBuilder(), icons = new StringBuilder(), metas = new StringBuilder(), tint = new StringBuilder();
            for (int d = 0; d < 16; d++) {
                String key;
                try { key = it.a(new iz(id, 1, d)); } catch (ArrayIndexOutOfBoundsException e) { key = null; }
                int icon;
                try { icon = it.a(d); } catch (ArrayIndexOutOfBoundsException e) { icon = -1; }
                String sep = d == 0 ? "" : ",";
                keys.append(sep).append(key == null ? "null" : "\"" + key + "\"");
                icons.append(sep).append(icon);
                metas.append(sep).append(it.b(d));
            }
            b.append(",\"keys\":[").append(keys).append("],\"icons\":[").append(icons).append("],\"metas\":[").append(metas).append(']');
            if (it instanceof yw) b.append(",\"heal\":").append(((yw) it).l()).append(",\"wolf\":").append(((yw) it).m());
            if (it instanceof wa) b.append(",\"armor\":[").append(((wa) it).bk).append(',').append(((wa) it).bl).append(',').append(((wa) it).bm).append(']');
            if (it instanceof tr) b.append(",\"record\":\"").append(((tr) it).a).append('"');
            StringBuilder fast = new StringBuilder(), harvest = new StringBuilder();
            for (int block = 1; block < 256; block++) {
                if (uu.m[block] == null) continue;
                float speed = it.a(one, uu.m[block]);
                if (speed != 1.0f) fast.append(fast.length() == 0 ? "" : ",").append('[').append(block).append(',').append(num(speed)).append(']');
                if (it.a(uu.m[block])) harvest.append(harvest.length() == 0 ? "" : ",").append(block);
            }
            b.append(",\"fast\":[").append(fast).append("],\"harvest\":[").append(harvest).append("]}");
            System.out.println(b);
        }
    }
}
