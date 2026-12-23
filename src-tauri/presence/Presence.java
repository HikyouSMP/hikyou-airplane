package io.hikyou;

import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import org.bukkit.Bukkit;
import org.bukkit.plugin.java.JavaPlugin;

public final class Presence extends JavaPlugin implements Runnable {
    // Dedicated frames on the child pipe, never Bukkit chat or rolling log files.
    private final PrintStream pipe = new PrintStream(
        new FileOutputStream(FileDescriptor.out), true, StandardCharsets.UTF_8);
    private static final String PREFIX = "HIKYOU_MAP_2:";

    @Override public void onEnable() {
        if (System.getenv("HIKYOU_LOCAL_MAP") != null)
            Bukkit.getScheduler().runTaskTimer(this, this, 20L, 10L);
    }

    @Override public void run() {
        StringBuilder frame = new StringBuilder(PREFIX)
            .append("{\"whitelist\":").append(Bukkit.hasWhitelist()).append(",\"online\":[");
        var players = Bukkit.getOnlinePlayers();
        boolean first = true;
        for (var player : players) {
            String name = player.getName();
            if (!name.matches("[A-Za-z0-9_]{1,16}")) continue;
            if (!first) frame.append(',');
            first = false;
            frame.append('"').append(name).append('"');
        }
        frame.append("],\"markers\":[");
        var worlds = Bukkit.getWorlds();
        var primary = worlds.isEmpty() ? null : worlds.get(0);
        int count = 0;
        for (var player : players) {
            var pos = player.getLocation();
            if (pos.getWorld() == null || (pos.getWorld() != primary &&
                !"minecraft:overworld".equals(pos.getWorld().getKey().toString()))) continue;
            String name = player.getName();
            if (!name.matches("[A-Za-z0-9_]{1,16}")) continue;
            if (count++ > 0) frame.append(',');
            frame.append("{\"name\":\"").append(name).append("\",\"x\":").append(pos.getX())
                .append(",\"z\":").append(pos.getZ()).append(",\"yaw\":").append(pos.getYaw());
            try {
                String type = player.getOpenInventory().getType().name();
                if ("WORKBENCH".equals(type)) frame.append(",\"activity\":\"crafting\"");
                if ("MERCHANT".equals(type)) frame.append(",\"activity\":\"trading\"");
            } catch (IncompatibleClassChangeError legacyView) {
                // Older Bukkit versions expose InventoryView as a class.
            }
            frame.append('}');
            if (count >= 32) break;
        }
        pipe.println(frame.append("]}"));
    }
}
