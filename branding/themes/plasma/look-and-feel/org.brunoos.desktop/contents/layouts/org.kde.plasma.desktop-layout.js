// BRUNO OS default desktop: wallpaper + a floating, centered dock.
var desktops = desktopsForActivity(currentActivity());
for (var i = 0; i < desktops.length; i++) {
    var d = desktops[i];
    d.wallpaperPlugin = "org.kde.image";
    d.currentConfigGroup = ["Wallpaper", "org.kde.image", "General"];
    d.writeConfig("Image", "file:///usr/share/wallpapers/BrunoOS/contents/images/3840x2160.png");
    d.writeConfig("FillMode", "2");
}

var dock = new Panel;
dock.location = "bottom";
dock.height = 2 * Math.floor(gridUnit * 2.8 / 2);
dock.alignment = "center";
dock.lengthMode = "fit";
dock.floating = true;
dock.opacity = "translucent";

var launcher = dock.addWidget("org.kde.plasma.kickoff");
launcher.currentConfigGroup = ["General"];
launcher.writeConfig("icon", "bruno-os");
launcher.writeConfig("favoritesPortedToKAstats", "true");

var tasks = dock.addWidget("org.kde.plasma.icontasks");
tasks.currentConfigGroup = ["General"];
tasks.writeConfig("launchers", [
    "applications:org.brunoos.ai.desktop",
    "applications:chromium-browser.desktop",
    "applications:org.kde.dolphin.desktop",
    "applications:libreoffice-writer.desktop",
    "applications:libreoffice-calc.desktop",
    "applications:org.brunoos.calculator.desktop",
    "applications:org.kde.konsole.desktop",
    "applications:org.kde.discover.desktop"
].join(","));
tasks.writeConfig("iconSpacing", "2");

dock.addWidget("org.kde.plasma.marginsseparator");
dock.addWidget("org.kde.plasma.systemtray");
var clock = dock.addWidget("org.kde.plasma.digitalclock");
clock.currentConfigGroup = ["Appearance"];
clock.writeConfig("showDate", "true");
