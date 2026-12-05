// The golden-file harness: DoThingsBot's own writer code (MagTools'
// SettingsFile and Setting, DoThingsBot's Config.Init, the SaveQueue
// XmlWriter, Newtonsoft.Json 11 on PlayerData and the GlobalStats fields),
// compiled by run.ps1 under Windows PowerShell 5.1 (.NET Framework 4.x)
// together with copies of the original sources, to write the files the
// Rust port's tests compare byte for byte.
//
// This file holds only the stand-ins the copied sources need (Util) and
// the scenarios; run.ps1 adds the original files.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading;
using System.Xml;
using Mag.Shared.Settings;
using Newtonsoft.Json;

namespace DoThingsBot {
    public static class Util {
        public static List<string> Echoes = new List<string>();
        public static List<string> Debug = new List<string>();
        public static void WriteToChat(string message, bool skipPluginName = false) { Echoes.Add(message); }
        public static void WriteToDebugLog(string message) { Debug.Add(message); }
        public static void LogException(Exception ex) { Echoes.Add("EXCEPTION " + ex.Message); }
    }

    // The GlobalStats fields, in declaration order (Stats/GlobalStats.cs:9-45).
    public class GlobalStatsFields {
        public Dictionary<string, int> salvageBagsUsed = new Dictionary<string, int>();
        public Dictionary<string, int> nonImbuesFailed = new Dictionary<string, int>();
        public Dictionary<string, int> imbuesLandedBySalvageType = new Dictionary<string, int>();
        public Dictionary<string, int> imbuesFailedBySalvageType = new Dictionary<string, int>();
        public Dictionary<string, int> commandsIssued = new Dictionary<string, int>();
        public Dictionary<string, int> donations = new Dictionary<string, int>();
        public string mostRecentDonation = "";
        public double lowestSuccessfulTinkerChance = 100;
        public string lowestSuccessfulTinkerChanceDescription = "";
        public double highestFailedTinkerChance = 0;
        public string highestFailedTinkerChanceDescription = "";
        public int highestPlayerImbueLandedStreak = 0;
        public string highestPlayerImbueLandedStreakName = "";
        public int highestPlayerImbueFailedStreak = 0;
        public string highestPlayerImbueFailedStreakName = "";
        public int currentImbueLandedStreak = 0;
        public int highestImbueLandedStreak = 0;
        public int currentImbueFailedStreak = 0;
        public int highestImbueFailedStreak = 0;
        public Dictionary<string, int> portalsSummoned = new Dictionary<string, int>();
        public int selfBuffsCasted = 0;
        public int playerBuffsCasted = 0;
        public int buffProfilesCasted = 0;
        public int fizzles = 0;
        public Dictionary<string, int> burnedComponents = new Dictionary<string, int>();
        public ulong operatingCost = 0;
        public ulong operatingRevenue = 0;
        public ulong timeSpentBuffing = 0;
        public ulong timeSpentSelfBuffing = 0;
        public ulong uptime = 0;
        public ulong startingUptime = 0;
    }

    public static class Golden {
        static string outDir;

        static void Copy(string from, string name) {
            File.Copy(from, Path.Combine(outDir, name), true);
        }

        static void WriteLines(string name, List<string> lines) {
            // One line per entry, LF, so the test can read it on any platform.
            File.WriteAllText(Path.Combine(outDir, name), string.Join("\n", lines.ToArray()) + "\n", new UTF8Encoding(false));
        }

        static void InitConfig(string path) {
            SettingsFile.Init(path, "DoThingsBot");
            Config.Init();
            SettingsFile.SaveXmlDocument();
        }

        public static void Run(string output, string work) {
            outDir = output;
            Directory.CreateDirectory(work);
            Thread.CurrentThread.CurrentCulture = new CultureInfo("en-US");

            // 1. A fresh config.xml.
            string fresh = Path.Combine(work, "fresh.xml");
            if (File.Exists(fresh)) File.Delete(fresh);
            Util.Echoes.Clear(); Util.Debug.Clear();
            InitConfig(fresh);
            Copy(fresh, "config_fresh.xml");
            WriteLines("config_fresh_debug.txt", Util.Debug);

            // 2. Changes, each saved as the setter saves it.
            Util.Echoes.Clear();
            Config.Bot.Enabled.Value = true;
            Config.Bot.Enabled.Value = true;
            Config.Bot.InfiniteItemIds.Value = new List<int> { -2147221234 };
            Config.Portals.PortalGems.Value = new List<string> { "aerlinthe|Aerlinthe Portal Gem|90|10236" };
            Config.Bot.Location.Value = "Bob's \"place\" & <stuff>";
            Config.Bot.StickySpotNS.Value = 42.1234567;
            Config.Bot.StickySpotEW.Value = -33.5;
            Config.Bot.StickySpotMaxDistance.Value = 0.1 + 0.2;
            Config.Bot.RecompVendorSellRate.Value = 0.5;
            Config.Bot.DefaultHeading.Value = -1;
            Config.Bot.DefaultHeading.Value = 400;
            Config.Bot.HarmlessMonsterWeenies.Value = new List<int>();
            Config.Announcements.StartupMessage.Value = "";
            Config.BuffBot.LimitBuffOtherLevel.Value = 8;
            Copy(fresh, "config_changed.xml");
            WriteLines("config_changed_echo.txt", Util.Echoes);

            // 3. An existing file missing several settings: only the last
            //    missing one is written back per login.
            string missing = Path.Combine(work, "missing.xml");
            XmlDocument doc = new XmlDocument();
            doc.Load(Path.Combine(outDir, "config_fresh.xml"));
            foreach (string xpath in new string[] { "DoThingsBot/Config/Bot/FastCastSelfBuffs", "DoThingsBot/Config/Portals/PortalGemLowCount", "DoThingsBot/Config/CraftBot/KeepEquipmentOnDelay" }) {
                XmlNode node = doc.SelectSingleNode(xpath);
                node.ParentNode.RemoveChild(node.PreviousSibling);
                node.ParentNode.RemoveChild(node);
            }
            doc.Save(missing);
            Copy(missing, "config_missing_input.xml");
            InitConfig(missing);
            Copy(missing, "config_missing_output.xml");

            // 4. A file written under a culture with a decimal comma.
            Thread.CurrentThread.CurrentCulture = new CultureInfo("de-DE");
            string comma = Path.Combine(work, "comma.xml");
            if (File.Exists(comma)) File.Delete(comma);
            InitConfig(comma);
            Copy(comma, "config_comma_fresh.xml");
            Config.Bot.StickySpotNS.Value = 42.5;
            Copy(comma, "config_comma_changed.xml");
            Thread.CurrentThread.CurrentCulture = new CultureInfo("en-US");

            // 5. queue.xml, as DoThingsBot.SaveQueue writes it.
            WriteQueue("queue_two.xml", new string[][] {
                new string[] { "Bob O'Neil", "heavy banes" },
                new string[] { "Al", "tinker & <x> \"y\"\t'z'" },
            });
            WriteQueue("queue_empty.xml", new string[0][]);

            // 6. Player files and stats.json (Newtonsoft.Json 11, Indented).
            var bob = new PlayerData("Bob");
            File.WriteAllText(Path.Combine(outDir, "player_fresh.json"), JsonConvert.SerializeObject(bob, Newtonsoft.Json.Formatting.Indented));
            bob.balance = -1260;
            bob.lowestSuccessfulTinkerChance = 33.3;
            bob.lowestSuccessfulTinkerChanceDescription = "Iron(wk7.5) on Steel \"Spear\" \\ x";
            bob.highestFailedTinkerChance = 0.1 + 0.2;
            bob.commandsIssued.Add("heavy", 2);
            bob.commandsIssued.Add("tinker", 1);
            bob.totalBuffsCast = 41;
            bob.totalBuffProfilesCast = 2;
            bob.fizzles = 1;
            bob.totalTimeSpentBuffing = 212;
            bob.itemIds.Add(-2147300001);
            bob.stolenItemIds.Add(-2147300000);
            bob.itemDescriptions.Add(-2147300000, "Iron Steel Spear:4500");
            bob.burnedComponents.Add("Prismatic Taper", 41);
            bob.donations.Add("Pyreal", 1000);
            bob.recipe = "Wedding Cake";
            bob.jobType = "buff";
            File.WriteAllText(Path.Combine(outDir, "player_bob.json"), JsonConvert.SerializeObject(bob, Newtonsoft.Json.Formatting.Indented));

            var g = new GlobalStatsFields();
            File.WriteAllText(Path.Combine(outDir, "stats_fresh.json"), JsonConvert.SerializeObject(g, Newtonsoft.Json.Formatting.Indented));
            g.salvageBagsUsed.Add("Iron", 3);
            g.commandsIssued.Add("tinker", 4);
            g.commandsIssued.Add("heavy", 1);
            g.mostRecentDonation = "Bob gave me Prismatic Taper x50";
            g.lowestSuccessfulTinkerChance = 33.3;
            g.lowestSuccessfulTinkerChanceDescription = "Iron(wk7.50) on Steel Spear for Bob";
            g.highestFailedTinkerChance = 1e21;
            g.uptime = 86400;
            g.startingUptime = 80000;
            g.operatingCost = 18446744073709551615UL;
            File.WriteAllText(Path.Combine(outDir, "stats_some.json"), JsonConvert.SerializeObject(g, Newtonsoft.Json.Formatting.Indented));
        }

        static void WriteQueue(string name, string[][] items) {
            XmlWriterSettings settings = new XmlWriterSettings();
            settings.Indent = true;
            settings.NewLineOnAttributes = true;
            XmlWriter writer = XmlWriter.Create(Path.Combine(outDir, name), settings);
            writer.WriteStartElement("Queue");
            foreach (var item in items) {
                writer.WriteStartElement("Item");
                writer.WriteAttributeString("PlayerName", null, item[0]);
                writer.WriteAttributeString("Command", null, item[1]);
                writer.WriteEndElement();
            }
            writer.WriteEndElement();
            writer.Close();
        }
    }
}
