package io.hikyou;

import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.util.regex.Pattern;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.inventory.CraftingMenu;
import net.minecraft.world.inventory.MerchantMenu;

public final class FabricPresence implements DedicatedServerModInitializer {
    private static final Pattern NAME = Pattern.compile("[a-zA-Z0-9_]{1,16}");
    private int ticks;

    @Override public void onInitializeServer() {
        if (!"1".equals(System.getenv("HIKYOU_LOCAL_MAP"))) return;
        var out = new PrintStream(new FileOutputStream(FileDescriptor.out), true, StandardCharsets.UTF_8);
        ServerTickEvents.END_SERVER_TICK.register(server -> {
            if (++ticks == 10) {
                ticks = 0;
                out.println(frame(server));
            }
        });
    }

    private static String frame(MinecraftServer server) {
        var online = new StringBuilder();
        var markers = new StringBuilder();
        int count = 0;
        for (var player : server.getPlayerList().getPlayers()) {
            String name = player.getGameProfile().name();
            if (!NAME.matcher(name).matches()) continue;
            if (!online.isEmpty()) online.append(',');
            online.append('"').append(name).append('"');
            if (count >= 32 || player.level() != server.overworld()) continue;
            if (count++ > 0) markers.append(',');
            markers.append("{\"name\":\"").append(name).append("\",\"x\":").append(player.getX())
                .append(",\"z\":").append(player.getZ()).append(",\"yaw\":").append(player.getYRot());
            if (player.containerMenu instanceof CraftingMenu) markers.append(",\"activity\":\"crafting\"");
            if (player.containerMenu instanceof MerchantMenu) markers.append(",\"activity\":\"trading\"");
            markers.append('}');
        }
        return "HIKYOU_MAP_2:{\"whitelist\":" + server.isUsingWhitelist()
            + ",\"online\":[" + online + "],\"markers\":[" + markers + "]}";
    }
}
