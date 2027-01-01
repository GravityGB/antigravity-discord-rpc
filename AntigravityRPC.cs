using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

namespace AntigravityRPC
{
    static class Program
    {
        private static Mutex _mutex;

        [STAThread]
        static void Main()
        {
            bool createdNew;
            _mutex = new Mutex(true, "Global\\AntigravityDiscordRPC_TrayApp", out createdNew);
            if (!createdNew)
            {
                return;
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new TrayAppContext());

            try { _mutex.ReleaseMutex(); } catch { }
            _mutex.Dispose();
        }
    }

    class ActivityInfo
    {
        public string Details;
        public string State;
        public string LargeImage;
    }

    class ConvAnnotation
    {
        public string Id;
        public string Title;
        public long ViewSec;
    }

    class ControlPanelForm : Form
    {
        private readonly TrayAppContext _ctx;

        private readonly Label _badgeLabel;
        private readonly Label _previewLine1;
        private readonly Label _previewLine2;
        private readonly Button _powerBtn;
        private readonly CheckBox _chkShowProject;
        private readonly CheckBox _chkShowConv;
        private readonly CheckBox _chkStartup;

        private bool _updatingUi = false;

        public ControlPanelForm(TrayAppContext ctx)
        {
            _ctx = ctx;

            this.Text = "Antigravity Discord RPC";
            this.FormBorderStyle = FormBorderStyle.None;
            this.StartPosition = FormStartPosition.Manual;
            this.ShowInTaskbar = false;
            this.TopMost = true;
            this.ClientSize = new Size(348, 412);
            this.BackColor = Color.FromArgb(11, 18, 32);
            this.ForeColor = Color.FromArgb(224, 236, 248);
            this.Font = new Font("Segoe UI", 9.5f);
            this.DoubleBuffered = true;
            this.KeyPreview = true;
            this.KeyDown += delegate(object s, KeyEventArgs e)
            {
                if (e.KeyCode == Keys.Escape) this.Hide();
            };
            this.Paint += OnFormPaint;

            // Header bar
            Panel header = new Panel();
            header.Bounds = new Rectangle(1, 1, 346, 52);
            header.BackColor = Color.FromArgb(15, 24, 42);
            this.Controls.Add(header);

            Label titleLbl = new Label();
            titleLbl.Text = "Antigravity Discord RPC";
            titleLbl.Font = new Font("Segoe UI Semibold", 11f, FontStyle.Bold);
            titleLbl.ForeColor = Color.FromArgb(236, 245, 255);
            titleLbl.Bounds = new Rectangle(16, 14, 195, 24);
            header.Controls.Add(titleLbl);

            _badgeLabel = new Label();
            _badgeLabel.Text = "● ON";
            _badgeLabel.Font = new Font("Segoe UI Semibold", 8.5f, FontStyle.Bold);
            _badgeLabel.ForeColor = Color.FromArgb(74, 222, 156);
            _badgeLabel.TextAlign = ContentAlignment.MiddleRight;
            _badgeLabel.Bounds = new Rectangle(214, 16, 86, 20);
            header.Controls.Add(_badgeLabel);

            Button closeBtn = new Button();
            closeBtn.Text = "✕";
            closeBtn.FlatStyle = FlatStyle.Flat;
            closeBtn.FlatAppearance.BorderSize = 0;
            closeBtn.FlatAppearance.MouseOverBackColor = Color.FromArgb(30, 46, 74);
            closeBtn.BackColor = Color.Transparent;
            closeBtn.ForeColor = Color.FromArgb(148, 172, 198);
            closeBtn.Font = new Font("Segoe UI", 9.5f, FontStyle.Bold);
            closeBtn.Cursor = Cursors.Hand;
            closeBtn.Bounds = new Rectangle(308, 11, 28, 28);
            closeBtn.Click += delegate { this.Hide(); };
            header.Controls.Add(closeBtn);

            // Live status preview card
            Panel previewCard = CreateCard(16, 66, 316, 74);
            this.Controls.Add(previewCard);

            Label prevHeader = new Label();
            prevHeader.Text = "CURRENT DISCORD STATUS";
            prevHeader.Font = new Font("Segoe UI Semibold", 7.5f, FontStyle.Bold);
            prevHeader.ForeColor = Color.FromArgb(100, 140, 175);
            prevHeader.Bounds = new Rectangle(12, 9, 290, 15);
            previewCard.Controls.Add(prevHeader);

            _previewLine1 = new Label();
            _previewLine1.Text = "Working on a project";
            _previewLine1.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Bold);
            _previewLine1.ForeColor = Color.FromArgb(232, 244, 255);
            _previewLine1.AutoEllipsis = true;
            _previewLine1.Bounds = new Rectangle(12, 27, 292, 20);
            previewCard.Controls.Add(_previewLine1);

            _previewLine2 = new Label();
            _previewLine2.Text = "Active Session";
            _previewLine2.Font = new Font("Segoe UI", 8.5f);
            _previewLine2.ForeColor = Color.FromArgb(132, 185, 215);
            _previewLine2.AutoEllipsis = true;
            _previewLine2.Bounds = new Rectangle(12, 47, 292, 18);
            previewCard.Controls.Add(_previewLine2);

            // Main Power Toggle Button
            _powerBtn = new Button();
            _powerBtn.Bounds = new Rectangle(16, 152, 316, 38);
            _powerBtn.FlatStyle = FlatStyle.Flat;
            _powerBtn.FlatAppearance.BorderSize = 1;
            _powerBtn.Font = new Font("Segoe UI Semibold", 9.5f, FontStyle.Bold);
            _powerBtn.Cursor = Cursors.Hand;
            _powerBtn.Click += delegate
            {
                _ctx.ToggleRpc();
            };
            this.Controls.Add(_powerBtn);

            // Privacy Card
            Panel privacyCard = CreateCard(16, 202, 316, 114);
            this.Controls.Add(privacyCard);

            Label privHeader = new Label();
            privHeader.Text = "PRIVACY OPTIONS";
            privHeader.Font = new Font("Segoe UI Semibold", 7.5f, FontStyle.Bold);
            privHeader.ForeColor = Color.FromArgb(100, 140, 175);
            privHeader.Bounds = new Rectangle(12, 10, 290, 15);
            privacyCard.Controls.Add(privHeader);

            _chkShowProject = new CheckBox();
            _chkShowProject.Text = "Show Project Name";
            _chkShowProject.Font = new Font("Segoe UI Semibold", 9.2f);
            _chkShowProject.ForeColor = Color.FromArgb(228, 240, 252);
            _chkShowProject.Cursor = Cursors.Hand;
            _chkShowProject.Bounds = new Rectangle(14, 30, 286, 22);
            _chkShowProject.CheckedChanged += delegate
            {
                if (!_updatingUi) _ctx.SetShowProjectName(_chkShowProject.Checked);
            };
            privacyCard.Controls.Add(_chkShowProject);

            Label projHint = new Label();
            projHint.Text = "Off (Private) hides project name as \"Working on a project\"";
            projHint.Font = new Font("Segoe UI", 7.8f);
            projHint.ForeColor = Color.FromArgb(124, 150, 176);
            projHint.Bounds = new Rectangle(31, 51, 276, 16);
            privacyCard.Controls.Add(projHint);

            _chkShowConv = new CheckBox();
            _chkShowConv.Text = "Show Conversation Name";
            _chkShowConv.Font = new Font("Segoe UI Semibold", 9.2f);
            _chkShowConv.ForeColor = Color.FromArgb(228, 240, 252);
            _chkShowConv.Cursor = Cursors.Hand;
            _chkShowConv.Bounds = new Rectangle(14, 72, 286, 22);
            _chkShowConv.CheckedChanged += delegate
            {
                if (!_updatingUi) _ctx.SetShowConversationName(_chkShowConv.Checked);
            };
            privacyCard.Controls.Add(_chkShowConv);

            Label convHint = new Label();
            convHint.Text = "Off (Private) hides your chat / conversation title";
            convHint.Font = new Font("Segoe UI", 7.8f);
            convHint.ForeColor = Color.FromArgb(124, 150, 176);
            convHint.Bounds = new Rectangle(31, 93, 276, 16);
            privacyCard.Controls.Add(convHint);

            // Startup Card
            Panel sysCard = CreateCard(16, 326, 316, 38);
            this.Controls.Add(sysCard);

            _chkStartup = new CheckBox();
            _chkStartup.Text = "Start with Windows";
            _chkStartup.Font = new Font("Segoe UI Semibold", 9.2f);
            _chkStartup.ForeColor = Color.FromArgb(228, 240, 252);
            _chkStartup.Cursor = Cursors.Hand;
            _chkStartup.Bounds = new Rectangle(14, 8, 286, 22);
            _chkStartup.CheckedChanged += delegate
            {
                if (!_updatingUi) _ctx.SetStartupFromUi(_chkStartup.Checked);
            };
            sysCard.Controls.Add(_chkStartup);

            // Footer buttons
            Button logBtn = CreateFooterBtn("Open Log", 16, 374, 96, Color.FromArgb(22, 34, 54), Color.FromArgb(184, 210, 232));
            logBtn.Click += delegate { _ctx.OpenLog(); };
            this.Controls.Add(logBtn);

            Button hideBtn = CreateFooterBtn("Hide", 122, 374, 96, Color.FromArgb(22, 34, 54), Color.FromArgb(184, 210, 232));
            hideBtn.Click += delegate { this.Hide(); };
            this.Controls.Add(hideBtn);

            Button exitBtn = CreateFooterBtn("Quit RPC", 228, 374, 104, Color.FromArgb(56, 24, 34), Color.FromArgb(248, 150, 162));
            exitBtn.Click += delegate { _ctx.ExitApp(); };
            this.Controls.Add(exitBtn);

            RefreshFromContext();
        }

        private Panel CreateCard(int x, int y, int w, int h)
        {
            Panel p = new Panel();
            p.Bounds = new Rectangle(x, y, w, h);
            p.BackColor = Color.FromArgb(17, 28, 46);
            p.Paint += delegate(object s, PaintEventArgs e)
            {
                using (Pen pen = new Pen(Color.FromArgb(34, 54, 82), 1f))
                    e.Graphics.DrawRectangle(pen, 0, 0, p.Width - 1, p.Height - 1);
            };
            return p;
        }

        private Button CreateFooterBtn(string text, int x, int y, int w, Color bg, Color fg)
        {
            Button b = new Button();
            b.Text = text;
            b.Bounds = new Rectangle(x, y, w, 28);
            b.FlatStyle = FlatStyle.Flat;
            b.FlatAppearance.BorderColor = Color.FromArgb(38, 58, 86);
            b.FlatAppearance.BorderSize = 1;
            b.BackColor = bg;
            b.ForeColor = fg;
            b.Font = new Font("Segoe UI Semibold", 8.5f);
            b.Cursor = Cursors.Hand;
            return b;
        }

        private void OnFormPaint(object sender, PaintEventArgs e)
        {
            using (Pen border = new Pen(Color.FromArgb(56, 120, 168), 1f))
            {
                e.Graphics.DrawRectangle(border, 0, 0, this.ClientSize.Width - 1, this.ClientSize.Height - 1);
            }
        }

        public void PositionNearTray()
        {
            Rectangle wa = Screen.PrimaryScreen.WorkingArea;
            int x = wa.Right - this.Width - 12;
            int y = wa.Bottom - this.Height - 12;
            this.Location = new Point(x, y);
        }

        public void RefreshFromContext()
        {
            if (this.IsDisposed) return;
            Action apply = delegate
            {
                _updatingUi = true;
                try
                {
                    bool on = _ctx.RpcEnabled;
                    _badgeLabel.Text = on ? "● ACTIVE" : "● PAUSED";
                    _badgeLabel.ForeColor = on ? Color.FromArgb(74, 222, 156) : Color.FromArgb(244, 122, 138);

                    if (on)
                    {
                        _powerBtn.Text = "Turn RPC Off";
                        _powerBtn.BackColor = Color.FromArgb(22, 54, 72);
                        _powerBtn.ForeColor = Color.FromArgb(126, 232, 242);
                        _powerBtn.FlatAppearance.BorderColor = Color.FromArgb(56, 160, 190);
                    }
                    else
                    {
                        _powerBtn.Text = "Turn RPC On";
                        _powerBtn.BackColor = Color.FromArgb(22, 66, 52);
                        _powerBtn.ForeColor = Color.FromArgb(110, 238, 180);
                        _powerBtn.FlatAppearance.BorderColor = Color.FromArgb(62, 178, 132);
                    }

                    _previewLine1.Text = string.IsNullOrEmpty(_ctx.LastDetails) ? "Waiting..." : _ctx.LastDetails;
                    _previewLine2.Text = string.IsNullOrEmpty(_ctx.LastState) ? "" : _ctx.LastState;

                    _chkShowProject.Checked = _ctx.ShowProjectName;
                    _chkShowConv.Checked = _ctx.ShowConversationName;
                    _chkStartup.Checked = _ctx.IsStartupEnabled();
                }
                finally
                {
                    _updatingUi = false;
                }
            };

            try
            {
                if (this.InvokeRequired) this.BeginInvoke(apply);
                else apply();
            }
            catch { }
        }
    }

    class TrayAppContext : ApplicationContext
    {
        private const string ClientId = "1579529336346771537";
        private const string StartupRegKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
        private const string StartupValueName = "AntigravityDiscordRPC";

        private const string ImgWork = "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-active.gif";
        private const string ImgFloat = "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-home.gif";
        private const string ImgSleep = "https://raw.githubusercontent.com/GravityGB/antigravity-discord-rpc/main/assets/antigravity-idle.gif";

        private readonly string _baseDir;
        private readonly string _logPath;
        private readonly string _settingsPath;
        private readonly string _userProfile;

        private readonly NotifyIcon _trayIcon;
        private readonly ContextMenuStrip _menu;
        private readonly ToolStripMenuItem _statusItem;
        private readonly ToolStripMenuItem _activityItem;
        private readonly ToolStripMenuItem _toggleItem;
        private readonly ToolStripMenuItem _showProjItem;
        private readonly ToolStripMenuItem _showConvItem;
        private readonly ToolStripMenuItem _startupItem;
        private ControlPanelForm _panelForm;

        private readonly Icon _iconOn;
        private readonly Icon _iconOff;

        private volatile bool _rpcEnabled = true;
        private volatile bool _showProjectName = true;
        private volatile bool _showConversationName = false;
        private volatile bool _running = true;

        private volatile string _lastDetails = "Connecting to Discord...";
        private volatile string _lastState = "";

        private readonly AutoResetEvent _wakeEvent = new AutoResetEvent(false);
        private readonly Thread _workerThread;

        private readonly Dictionary<string, string> _convProjectIdCache = new Dictionary<string, string>();
        private NamedPipeClientStream _pipe;
        private long _startUnix;

        private bool _sessionInitialized = false;
        private DateTime _lastUserActivityTime = DateTime.Now;
        private uint _lastInputTick = 0;
        private string _lastRawTitle = null;

        [StructLayout(LayoutKind.Sequential)]
        private struct LASTINPUTINFO
        {
            public uint cbSize;
            public uint dwTime;
        }

        [DllImport("user32.dll")]
        private static extern bool GetLastInputInfo(ref LASTINPUTINFO plii);

        [DllImport("user32.dll")]
        private static extern IntPtr GetForegroundWindow();

        [DllImport("user32.dll")]
        private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

        public bool RpcEnabled { get { return _rpcEnabled; } }
        public bool ShowProjectName { get { return _showProjectName; } }
        public bool ShowConversationName { get { return _showConversationName; } }
        public string LastDetails { get { return _lastDetails; } }
        public string LastState { get { return _lastState; } }

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        private static extern bool DestroyIcon(IntPtr handle);

        public TrayAppContext()
        {
            _baseDir = AppDomain.CurrentDomain.BaseDirectory;
            _logPath = Path.Combine(_baseDir, "rpc.log");
            _settingsPath = Path.Combine(_baseDir, "settings.ini");
            _userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

            LoadSettings();

            _iconOn = CreateTrayIcon(true);
            _iconOff = CreateTrayIcon(false);

            _menu = new ContextMenuStrip();

            _statusItem = new ToolStripMenuItem("Antigravity RPC: " + (_rpcEnabled ? "ON" : "OFF"));
            _statusItem.Enabled = false;

            _activityItem = new ToolStripMenuItem("Starting...");
            _activityItem.Enabled = false;

            ToolStripMenuItem openPanelItem = new ToolStripMenuItem("Open Control Panel");
            openPanelItem.Font = new Font(openPanelItem.Font, FontStyle.Bold);
            openPanelItem.Click += delegate { ToggleControlPanel(true); };

            _toggleItem = new ToolStripMenuItem(_rpcEnabled ? "Turn RPC Off" : "Turn RPC On");
            _toggleItem.Click += delegate { ToggleRpc(); };

            _showProjItem = new ToolStripMenuItem("Show Project Name");
            _showProjItem.Checked = _showProjectName;
            _showProjItem.Click += delegate { SetShowProjectName(!_showProjectName); };

            _showConvItem = new ToolStripMenuItem("Show Conversation Name");
            _showConvItem.Checked = _showConversationName;
            _showConvItem.Click += delegate { SetShowConversationName(!_showConversationName); };

            _startupItem = new ToolStripMenuItem("Start with Windows");
            _startupItem.Checked = IsStartupEnabled();
            _startupItem.Click += delegate { SetStartupFromUi(!IsStartupEnabled()); };

            ToolStripMenuItem logItem = new ToolStripMenuItem("Open Log");
            logItem.Click += delegate { OpenLog(); };

            ToolStripMenuItem exitItem = new ToolStripMenuItem("Exit");
            exitItem.Click += delegate { ExitApp(); };

            _menu.Items.Add(_statusItem);
            _menu.Items.Add(_activityItem);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(openPanelItem);
            _menu.Items.Add(_toggleItem);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(_showProjItem);
            _menu.Items.Add(_showConvItem);
            _menu.Items.Add(_startupItem);
            _menu.Items.Add(logItem);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(exitItem);

            _trayIcon = new NotifyIcon();
            _trayIcon.Icon = _rpcEnabled ? _iconOn : _iconOff;
            _trayIcon.Text = "Antigravity Discord RPC";
            _trayIcon.ContextMenuStrip = _menu;
            _trayIcon.Visible = true;
            _trayIcon.MouseClick += OnTrayMouseClick;

            WriteLog("Antigravity Discord RPC tray app started (PID: " + Process.GetCurrentProcess().Id +
                ", ClientId: " + ClientId + ", ShowProject: " + _showProjectName + ", ShowConv: " + _showConversationName + ")");

            _workerThread = new Thread(WorkerLoop);
            _workerThread.IsBackground = true;
            _workerThread.Start();
        }

        private void OnTrayMouseClick(object sender, MouseEventArgs e)
        {
            if (e.Button == MouseButtons.Left)
            {
                ToggleControlPanel(false);
            }
        }

        private void ToggleControlPanel(bool forceShow)
        {
            if (_panelForm == null || _panelForm.IsDisposed)
            {
                _panelForm = new ControlPanelForm(this);
            }

            if (_panelForm.Visible && !forceShow)
            {
                _panelForm.Hide();
            }
            else
            {
                _panelForm.RefreshFromContext();
                _panelForm.PositionNearTray();
                _panelForm.Show();
                _panelForm.Activate();
            }
        }

        public void ToggleRpc()
        {
            _rpcEnabled = !_rpcEnabled;
            SaveSettings();
            WriteLog("User toggled RPC -> " + (_rpcEnabled ? "ON" : "OFF"));
            UpdateUiState(_rpcEnabled ? "Connecting..." : "Paused (RPC Off)", _rpcEnabled ? "" : "Discord presence hidden");
            _wakeEvent.Set();
        }

        public void SetShowProjectName(bool show)
        {
            _showProjectName = show;
            SaveSettings();
            WriteLog("Privacy setting: ShowProjectName -> " + show);
            SyncMenuAndPanel();
            _wakeEvent.Set();
        }

        public void SetShowConversationName(bool show)
        {
            _showConversationName = show;
            SaveSettings();
            WriteLog("Privacy setting: ShowConversationName -> " + show);
            SyncMenuAndPanel();
            _wakeEvent.Set();
        }

        public void SetStartupFromUi(bool enable)
        {
            SetStartupEnabled(enable);
            WriteLog("Auto-start with Windows -> " + (IsStartupEnabled() ? "Enabled" : "Disabled"));
            SyncMenuAndPanel();
        }

        public void OpenLog()
        {
            try
            {
                if (!File.Exists(_logPath)) File.WriteAllText(_logPath, "");
                Process.Start("notepad.exe", _logPath);
            }
            catch { }
        }

        public void ExitApp()
        {
            WriteLog("Exiting Antigravity Discord RPC tray app.");
            _running = false;
            _wakeEvent.Set();
            try { _workerThread.Join(1500); } catch { }
            ClosePipe();
            if (_panelForm != null && !_panelForm.IsDisposed)
            {
                try { _panelForm.Close(); _panelForm.Dispose(); } catch { }
            }
            _trayIcon.Visible = false;
            _trayIcon.Dispose();
            if (_iconOn != null) _iconOn.Dispose();
            if (_iconOff != null) _iconOff.Dispose();
            ExitThread();
        }

        private void LoadSettings()
        {
            if (!File.Exists(_settingsPath)) return;
            try
            {
                foreach (string line in File.ReadAllLines(_settingsPath, Encoding.UTF8))
                {
                    int eq = line.IndexOf('=');
                    if (eq <= 0) continue;
                    string k = line.Substring(0, eq).Trim().ToLowerInvariant();
                    string v = line.Substring(eq + 1).Trim().ToLowerInvariant();
                    bool bv = (v == "true" || v == "1" || v == "yes");
                    if (k == "rpcenabled") _rpcEnabled = bv;
                    else if (k == "showprojectname") _showProjectName = bv;
                    else if (k == "showconversationname") _showConversationName = bv;
                }
            }
            catch { }
        }

        private void SaveSettings()
        {
            try
            {
                string content =
                    "rpcEnabled=" + (_rpcEnabled ? "true" : "false") + Environment.NewLine +
                    "showProjectName=" + (_showProjectName ? "true" : "false") + Environment.NewLine +
                    "showConversationName=" + (_showConversationName ? "true" : "false") + Environment.NewLine;
                File.WriteAllText(_settingsPath, content, Encoding.UTF8);
            }
            catch { }
        }

        private void SyncMenuAndPanel()
        {
            UpdateUiState(_lastDetails, _lastState);
        }

        private void UpdateUiState(string details, string state)
        {
            _lastDetails = details ?? "";
            _lastState = state ?? "";

            string combined = string.IsNullOrEmpty(state) ? _lastDetails : (_lastDetails + " — " + _lastState);

            Action update = delegate
            {
                bool on = _rpcEnabled;
                _statusItem.Text = on ? "Antigravity RPC: ON" : "Antigravity RPC: OFF";
                _toggleItem.Text = on ? "Turn RPC Off" : "Turn RPC On";
                _showProjItem.Checked = _showProjectName;
                _showConvItem.Checked = _showConversationName;
                _startupItem.Checked = IsStartupEnabled();
                _activityItem.Text = Truncate(combined, 48);
                _trayIcon.Icon = on ? _iconOn : _iconOff;
                string tip = on ? ("Antigravity RPC (ON)\n" + Truncate(_lastDetails, 38)) : "Antigravity RPC (OFF)";
                _trayIcon.Text = tip.Length > 63 ? tip.Substring(0, 63) : tip;
            };

            try
            {
                if (!_menu.IsDisposed)
                {
                    if (_menu.InvokeRequired) _menu.BeginInvoke(update);
                    else update();
                }
            }
            catch { }

            if (_panelForm != null && !_panelForm.IsDisposed)
            {
                _panelForm.RefreshFromContext();
            }
        }

        public bool IsStartupEnabled()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(StartupRegKey, false))
                {
                    if (key == null) return false;
                    object val = key.GetValue(StartupValueName);
                    return val != null && val.ToString().Length > 0;
                }
            }
            catch { return false; }
        }

        private void SetStartupEnabled(bool enable)
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(StartupRegKey, true))
                {
                    if (key == null) return;
                    if (enable)
                    {
                        key.SetValue(StartupValueName, "\"" + Application.ExecutablePath + "\"");
                    }
                    else
                    {
                        key.DeleteValue(StartupValueName, false);
                    }
                }
            }
            catch (Exception ex)
            {
                WriteLog("Startup registry error: " + ex.Message);
            }
        }

        private Icon CreateTrayIcon(bool active)
        {
            using (Bitmap bmp = new Bitmap(32, 32))
            using (Graphics g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(Color.Transparent);

                Color bgColor = active ? Color.FromArgb(14, 24, 38) : Color.FromArgb(46, 50, 56);
                Color ringColor = active ? Color.FromArgb(69, 201, 214) : Color.FromArgb(120, 126, 134);
                Color archColor = active ? Color.FromArgb(96, 224, 245) : Color.FromArgb(165, 170, 176);

                using (SolidBrush bg = new SolidBrush(bgColor))
                    g.FillEllipse(bg, 1, 1, 30, 30);

                using (Pen ring = new Pen(ringColor, 2.2f))
                    g.DrawEllipse(ring, 2, 2, 28, 28);

                using (Pen arch = new Pen(archColor, 3.4f))
                {
                    arch.StartCap = LineCap.Round;
                    arch.EndCap = LineCap.Round;
                    arch.LineJoin = LineJoin.Round;
                    PointF[] pts = new PointF[]
                    {
                        new PointF(9.5f, 23f),
                        new PointF(16f, 8.5f),
                        new PointF(22.5f, 23f)
                    };
                    g.DrawLines(arch, pts);
                }

                Color dotColor = active ? Color.FromArgb(74, 222, 156) : Color.FromArgb(244, 122, 138);
                using (SolidBrush dot = new SolidBrush(dotColor))
                    g.FillEllipse(dot, 22, 22, 8, 8);

                IntPtr hIcon = bmp.GetHicon();
                Icon clone = (Icon)Icon.FromHandle(hIcon).Clone();
                DestroyIcon(hIcon);
                return clone;
            }
        }

        private void WriteLog(string msg)
        {
            try
            {
                string line = "[" + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "] " + msg + Environment.NewLine;
                File.AppendAllText(_logPath, line, Encoding.UTF8);
            }
            catch { }
        }

        private static long NowUnix()
        {
            return (long)(DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).TotalSeconds;
        }

        private static string Truncate(string text, int maxLen)
        {
            if (string.IsNullOrEmpty(text)) return "";
            string t = text.Trim();
            if (t.Length > maxLen) return t.Substring(0, maxLen - 3) + "...";
            return t;
        }

        private static string JsonEscape(string s)
        {
            if (s == null) return "";
            StringBuilder sb = new StringBuilder(s.Length + 8);
            for (int i = 0; i < s.Length; i++)
            {
                char c = s[i];
                switch (c)
                {
                    case '\\': sb.Append("\\\\"); break;
                    case '"': sb.Append("\\\""); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 32) sb.AppendFormat("\\u{0:x4}", (int)c);
                        else sb.Append(c);
                        break;
                }
            }
            return sb.ToString();
        }

        private void ClosePipe()
        {
            if (_pipe != null)
            {
                try { _pipe.Dispose(); } catch { }
                _pipe = null;
            }
        }

        private void SendFrame(NamedPipeClientStream pipe, int opcode, string json)
        {
            byte[] body = Encoding.UTF8.GetBytes(json);
            byte[] frame = new byte[8 + body.Length];
            Buffer.BlockCopy(BitConverter.GetBytes(opcode), 0, frame, 0, 4);
            Buffer.BlockCopy(BitConverter.GetBytes(body.Length), 0, frame, 4, 4);
            Buffer.BlockCopy(body, 0, frame, 8, body.Length);
            pipe.Write(frame, 0, frame.Length);
            pipe.Flush();
        }

        private string ReadFrame(NamedPipeClientStream pipe, out int opcode)
        {
            byte[] header = new byte[8];
            int read = 0;
            while (read < 8)
            {
                int n = pipe.Read(header, read, 8 - read);
                if (n <= 0) throw new IOException("Pipe closed reading header");
                read += n;
            }
            opcode = BitConverter.ToInt32(header, 0);
            int len = BitConverter.ToInt32(header, 4);
            if (len < 0 || len > 1048576) throw new IOException("Invalid frame length: " + len);
            byte[] body = new byte[len];
            read = 0;
            while (read < len)
            {
                int n = pipe.Read(body, read, len - read);
                if (n <= 0) throw new IOException("Pipe closed reading body");
                read += n;
            }
            return Encoding.UTF8.GetString(body);
        }

        private NamedPipeClientStream ConnectDiscord()
        {
            for (int i = 0; i <= 9; i++)
            {
                string pipeName = "discord-ipc-" + i;
                NamedPipeClientStream pipe = null;
                try
                {
                    pipe = new NamedPipeClientStream(".", pipeName, PipeDirection.InOut);
                    pipe.Connect(1200);
                    if (pipe.IsConnected)
                    {
                        string hs = "{\"v\":1,\"client_id\":\"" + ClientId + "\"}";
                        SendFrame(pipe, 0, hs);
                        int op;
                        string resp = ReadFrame(pipe, out op);
                        if (op == 1)
                        {
                            WriteLog("Connected to " + pipeName + " (opcode 1)");
                            return pipe;
                        }
                        WriteLog("Handshake rejected on " + pipeName + " (opcode " + op + "): " + resp);
                        pipe.Dispose();
                    }
                }
                catch
                {
                    if (pipe != null) { try { pipe.Dispose(); } catch { } }
                }
            }
            return null;
        }

        private Dictionary<string, string> GetProjectsMap()
        {
            Dictionary<string, string> map = new Dictionary<string, string>();
            string projDir = Path.Combine(_userProfile, @".gemini\config\projects");
            if (!Directory.Exists(projDir)) return map;

            Regex idRe = new Regex("\"id\"\\s*:\\s*\"([^\"]+)\"");
            Regex nameRe = new Regex("\"name\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");

            foreach (string file in Directory.GetFiles(projDir, "*.json"))
            {
                try
                {
                    string raw = File.ReadAllText(file, Encoding.UTF8);
                    if (raw.Contains("\"sidecar\"")) continue;
                    Match mId = idRe.Match(raw);
                    Match mName = nameRe.Match(raw);
                    if (mId.Success && mName.Success)
                    {
                        string id = mId.Groups[1].Value;
                        string name = mName.Groups[1].Value.Replace("\\\"", "\"").Replace("\\\\", "\\");
                        if (!string.IsNullOrEmpty(id) && !string.IsNullOrEmpty(name))
                            map[id] = name;
                    }
                }
                catch { }
            }
            return map;
        }

        private List<ConvAnnotation> GetAnnotations()
        {
            List<ConvAnnotation> list = new List<ConvAnnotation>();
            string annDir = Path.Combine(_userProfile, @".gemini\antigravity\annotations");
            if (!Directory.Exists(annDir)) return list;

            Regex titleRe = new Regex("title\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");
            Regex viewRe = new Regex("last_user_view_time\\s*:\\s*\\{\\s*seconds\\s*:\\s*(\\d+)");

            foreach (string file in Directory.GetFiles(annDir, "*.pbtxt"))
            {
                try
                {
                    string raw = File.ReadAllText(file, Encoding.UTF8);
                    Match mTitle = titleRe.Match(raw);
                    if (!mTitle.Success) continue;
                    string title = mTitle.Groups[1].Value.Replace("\\\"", "\"").Replace("\\\\", "\\");
                    long sec = 0;
                    Match mView = viewRe.Match(raw);
                    if (mView.Success) long.TryParse(mView.Groups[1].Value, out sec);
                    list.Add(new ConvAnnotation
                    {
                        Id = Path.GetFileNameWithoutExtension(file),
                        Title = title,
                        ViewSec = sec
                    });
                }
                catch { }
            }
            return list;
        }

        private string ScanFileForProject(string filePath, Dictionary<string, string> projectsMap, out bool sawOutside)
        {
            sawOutside = false;
            if (!File.Exists(filePath)) return null;

            try
            {
                byte[] buf;
                using (FileStream fs = File.Open(filePath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                {
                    int readLen = (int)Math.Min(524288L, fs.Length);
                    buf = new byte[readLen];
                    fs.Read(buf, 0, readLen);
                }
                string txt = Encoding.ASCII.GetString(buf);
                int bestIdx = int.MaxValue;
                string bestProjectId = "";

                int outsideIdx = txt.IndexOf("outside-of-project", StringComparison.Ordinal);
                if (outsideIdx >= 0)
                {
                    bestIdx = outsideIdx;
                    sawOutside = true;
                }

                foreach (KeyValuePair<string, string> kv in projectsMap)
                {
                    int idx = txt.IndexOf(kv.Key, StringComparison.Ordinal);
                    if (idx >= 0 && idx < bestIdx)
                    {
                        bestIdx = idx;
                        bestProjectId = kv.Key;
                    }
                }

                return string.IsNullOrEmpty(bestProjectId) ? null : bestProjectId;
            }
            catch
            {
                return null;
            }
        }

        private string GetProjectForConversation(string convId, Dictionary<string, string> projectsMap)
        {
            if (string.IsNullOrEmpty(convId) || projectsMap.Count == 0) return null;

            string cachedProjectId;
            if (_convProjectIdCache.TryGetValue(convId, out cachedProjectId))
            {
                if (string.IsNullOrEmpty(cachedProjectId)) return null;
                string liveName;
                if (projectsMap.TryGetValue(cachedProjectId, out liveName)) return liveName;
                return null;
            }

            string dbPath = Path.Combine(_userProfile, @".gemini\antigravity\conversations\" + convId + ".db");
            string walPath = dbPath + "-wal";

            bool sawOutsideDb;
            string bestProjectId = ScanFileForProject(dbPath, projectsMap, out sawOutsideDb);
            bool sawOutsideWal = false;
            if (string.IsNullOrEmpty(bestProjectId) && !sawOutsideDb)
            {
                bestProjectId = ScanFileForProject(walPath, projectsMap, out sawOutsideWal);
            }

            if (!string.IsNullOrEmpty(bestProjectId))
            {
                _convProjectIdCache[convId] = bestProjectId;
                string resolvedName;
                return projectsMap.TryGetValue(bestProjectId, out resolvedName) ? resolvedName : null;
            }

            if (sawOutsideDb || sawOutsideWal)
            {
                _convProjectIdCache[convId] = "";
            }
            return null;
        }

        private double GetLastChatOrAgentActivityAgeMinutes(string focusedConvId)
        {
            DateTime latest = DateTime.MinValue;

            if (!string.IsNullOrEmpty(focusedConvId))
            {
                DateTime t = GetConvLastActivityTime(focusedConvId);
                if (t > latest) latest = t;
            }

            string convDir = Path.Combine(_userProfile, @".gemini\antigravity\conversations");
            if (Directory.Exists(convDir))
            {
                try
                {
                    foreach (string f in Directory.GetFiles(convDir, "*.db-wal"))
                    {
                        DateTime t = File.GetLastWriteTime(f);
                        if (t > latest) latest = t;
                    }
                    foreach (string f in Directory.GetFiles(convDir, "*.db"))
                    {
                        DateTime t = File.GetLastWriteTime(f);
                        if (t > latest) latest = t;
                    }
                }
                catch { }
            }

            string brainRoot = Path.Combine(_userProfile, @".gemini\antigravity\brain");
            if (Directory.Exists(brainRoot))
            {
                try
                {
                    foreach (string dir in Directory.GetDirectories(brainRoot))
                    {
                        string tr = Path.Combine(dir, @".system_generated\logs\transcript.jsonl");
                        if (File.Exists(tr))
                        {
                            DateTime t = File.GetLastWriteTime(tr);
                            if (t > latest) latest = t;
                        }
                        string tf = Path.Combine(dir, "task.md");
                        if (File.Exists(tf))
                        {
                            DateTime t = File.GetLastWriteTime(tf);
                            if (t > latest) latest = t;
                        }
                    }
                }
                catch { }
            }

            if (latest == DateTime.MinValue) return 999.0;
            return (DateTime.Now - latest).TotalMinutes;
        }

        private DateTime GetConvLastActivityTime(string convId)
        {
            DateTime latest = DateTime.MinValue;
            string brainDir = Path.Combine(_userProfile, @".gemini\antigravity\brain\" + convId);
            string tr = Path.Combine(brainDir, @".system_generated\logs\transcript.jsonl");
            if (File.Exists(tr))
            {
                DateTime t = File.GetLastWriteTime(tr);
                if (t > latest) latest = t;
            }
            string tf = Path.Combine(brainDir, "task.md");
            if (File.Exists(tf))
            {
                DateTime t = File.GetLastWriteTime(tf);
                if (t > latest) latest = t;
            }
            string convBase = Path.Combine(_userProfile, @".gemini\antigravity\conversations\" + convId);
            if (File.Exists(convBase + ".db-wal"))
            {
                DateTime t = File.GetLastWriteTime(convBase + ".db-wal");
                if (t > latest) latest = t;
            }
            if (File.Exists(convBase + ".db"))
            {
                DateTime t = File.GetLastWriteTime(convBase + ".db");
                if (t > latest) latest = t;
            }
            return latest;
        }

        private void UpdateUserActivity(Process[] agyProcs, string rawTitle)
        {
            LASTINPUTINFO lii = new LASTINPUTINFO();
            lii.cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO));
            bool gotInput = GetLastInputInfo(ref lii);

            if (!_sessionInitialized)
            {
                _sessionInitialized = true;
                _lastUserActivityTime = DateTime.Now;
                _lastRawTitle = rawTitle;
                if (gotInput) _lastInputTick = lii.dwTime;
                return;
            }

            if (_lastRawTitle != null && rawTitle != _lastRawTitle)
            {
                _lastUserActivityTime = DateTime.Now;
            }
            _lastRawTitle = rawTitle;

            if (gotInput && lii.dwTime != _lastInputTick)
            {
                IntPtr fg = GetForegroundWindow();
                if (fg != IntPtr.Zero)
                {
                    uint fgPid;
                    GetWindowThreadProcessId(fg, out fgPid);
                    foreach (Process p in agyProcs)
                    {
                        try
                        {
                            if ((uint)p.Id == fgPid)
                            {
                                _lastUserActivityTime = DateTime.Now;
                                break;
                            }
                        }
                        catch { }
                    }
                }
                _lastInputTick = lii.dwTime;
            }
        }

        private bool IsIdle(string focusedConvId, double thresholdMinutes)
        {
            double userAge = (DateTime.Now - _lastUserActivityTime).TotalMinutes;
            double chatAge = GetLastChatOrAgentActivityAgeMinutes(focusedConvId);
            return Math.Min(userAge, chatAge) >= thresholdMinutes;
        }

        private ActivityInfo DetectActivity(Process[] agyProcs)
        {
            const double IdleThresholdMinutes = 5.0;
            bool showProj = _showProjectName;
            bool showConv = _showConversationName;

            string rawTitle = "";
            foreach (Process p in agyProcs)
            {
                try
                {
                    if (!string.IsNullOrEmpty(p.MainWindowTitle))
                    {
                        string t = p.MainWindowTitle.Trim();
                        if (t.Length > 0) { rawTitle = t; break; }
                    }
                }
                catch { }
            }

            UpdateUserActivity(agyProcs, rawTitle);

            string cleanTitle = rawTitle.Trim();
            if (cleanTitle.EndsWith("..."))
            {
                cleanTitle = cleanTitle.Substring(0, cleanTitle.Length - 3).TrimEnd();
            }
            else if (cleanTitle.EndsWith("\u2026"))
            {
                cleanTitle = cleanTitle.Substring(0, cleanTitle.Length - 1).TrimEnd();
            }
            cleanTitle = Regex.Replace(
                cleanTitle,
                @"\s+[-—](?:\s*(?:A(?:n(?:t(?:i(?:g(?:r(?:a(?:v(?:i(?:t(?:y)?)?)?)?)?)?)?)?)?)?)?)?$",
                ""
            ).Trim();

            // 1. Special app screens
            if (string.IsNullOrEmpty(cleanTitle) ||
                cleanTitle == "Antigravity" || cleanTitle == "Home" ||
                cleanTitle == "New Chat" || cleanTitle == "New chat")
            {
                bool isIdleHome = IsIdle(null, IdleThresholdMinutes);
                return new ActivityInfo
                {
                    Details = "On Home Screen",
                    State = isIdleHome ? "Idling..." : "In Antigravity",
                    LargeImage = isIdleHome ? ImgSleep : ImgFloat
                };
            }

            if (cleanTitle == "Settings" || cleanTitle == "Customizations" ||
                cleanTitle == "Plugins" || cleanTitle == "Marketplace" || cleanTitle == "Extensions")
            {
                bool isIdleSettings = IsIdle(null, IdleThresholdMinutes);
                return new ActivityInfo
                {
                    Details = "Configuring Antigravity",
                    State = isIdleSettings ? "Idling..." : cleanTitle,
                    LargeImage = isIdleSettings ? ImgSleep : ImgFloat
                };
            }

            Dictionary<string, string> projectsMap = GetProjectsMap();

            // 2. Direct Project view
            foreach (string proj in projectsMap.Values)
            {
                if (proj == cleanTitle || (cleanTitle.Length >= 4 && proj.StartsWith(cleanTitle, StringComparison.Ordinal)))
                {
                    bool isIdleProj = IsIdle(null, IdleThresholdMinutes);
                    if (isIdleProj && !showProj)
                    {
                        return new ActivityInfo
                        {
                            Details = "Idling...",
                            State = null,
                            LargeImage = ImgSleep
                        };
                    }
                    return new ActivityInfo
                    {
                        Details = showProj ? ("Project: " + Truncate(proj, 110)) : "Working on a project",
                        State = isIdleProj ? "Idling..." : "Active Session",
                        LargeImage = isIdleProj ? ImgSleep : ImgWork
                    };
                }
            }

            // 3. Conversation view
            List<ConvAnnotation> annotations = GetAnnotations();
            ConvAnnotation matched = null;
            foreach (ConvAnnotation a in annotations)
            {
                if (a.Title == cleanTitle ||
                    (cleanTitle.Length >= 6 && a.Title.StartsWith(cleanTitle, StringComparison.Ordinal)) ||
                    cleanTitle.StartsWith(a.Title + " -", StringComparison.Ordinal) ||
                    cleanTitle.StartsWith(a.Title + " —", StringComparison.Ordinal))
                {
                    if (matched == null || a.ViewSec > matched.ViewSec) matched = a;
                }
            }

            if (matched != null)
            {
                bool isIdle = IsIdle(matched.Id, IdleThresholdMinutes);
                string projName = GetProjectForConversation(matched.Id, projectsMap);
                bool hasProj = !string.IsNullOrEmpty(projName);

                string details;
                string state;

                if (hasProj && showProj && showConv)
                {
                    details = "Project: " + Truncate(projName, 110);
                    state = isIdle ? "Idling..." : ("Chat: " + Truncate(matched.Title, 110));
                }
                else if (hasProj && showProj)
                {
                    details = "Project: " + Truncate(projName, 110);
                    state = isIdle ? "Idling..." : "Active Session";
                }
                else if (showConv)
                {
                    details = "Chat: " + Truncate(matched.Title, 110);
                    state = isIdle ? "Idling..." : "Active Session";
                }
                else if (isIdle)
                {
                    details = "Idling...";
                    state = null;
                }
                else
                {
                    details = "Working on a project";
                    state = "Active Session";
                }

                return new ActivityInfo
                {
                    Details = details,
                    State = state,
                    LargeImage = isIdle ? ImgSleep : ImgWork
                };
            }

            // 4. Fallback
            bool isIdleFallback = IsIdle(null, IdleThresholdMinutes);
            if (isIdleFallback)
            {
                return new ActivityInfo
                {
                    Details = "Idling...",
                    State = null,
                    LargeImage = ImgSleep
                };
            }
            return new ActivityInfo
            {
                Details = "Working on a project",
                State = "Active Session",
                LargeImage = ImgWork
            };
        }

        private void WorkerLoop()
        {
            string lastKey = "";
            DateTime lastSend = DateTime.MinValue;
            bool loggedFirst = false;
            int myPid = Process.GetCurrentProcess().Id;

            while (_running)
            {
                if (!_rpcEnabled)
                {
                    if (_pipe != null)
                    {
                        ClosePipe();
                        lastKey = "";
                        loggedFirst = false;
                        WriteLog("RPC turned OFF; disconnected from Discord.");
                    }
                    UpdateUiState("Paused (RPC Off)", "Discord presence hidden");
                    _wakeEvent.WaitOne(2000);
                    continue;
                }

                Process[] agyProcs = Process.GetProcessesByName("Antigravity");
                if (agyProcs.Length == 0)
                {
                    _sessionInitialized = false;
                    _lastRawTitle = null;
                    if (_pipe != null)
                    {
                        ClosePipe();
                        lastKey = "";
                        loggedFirst = false;
                        WriteLog("Antigravity closed; disconnected from Discord.");
                    }
                    UpdateUiState("Waiting for Antigravity...", "Open Antigravity App to show status");
                    _wakeEvent.WaitOne(4000);
                    continue;
                }

                if (_pipe == null || !_pipe.IsConnected)
                {
                    _pipe = ConnectDiscord();
                    if (_pipe == null)
                    {
                        UpdateUiState("Waiting for Discord...", "Make sure Discord desktop is running");
                        _wakeEvent.WaitOne(5000);
                        continue;
                    }
                    _startUnix = NowUnix();
                    lastKey = "";
                    loggedFirst = false;
                }

                ActivityInfo act = DetectActivity(agyProcs);
                foreach (Process p in agyProcs) { try { p.Dispose(); } catch { } }

                string key = act.Details + "|" + act.State + "|" + act.LargeImage;
                double elapsed = (DateTime.Now - lastSend).TotalSeconds;

                if (key != lastKey || elapsed >= 60.0)
                {
                    string statePart = string.IsNullOrEmpty(act.State)
                        ? ""
                        : (",\"state\":\"" + JsonEscape(act.State) + "\"");

                    string payload =
                        "{\"cmd\":\"SET_ACTIVITY\",\"args\":{\"pid\":" + myPid +
                        ",\"activity\":{\"details\":\"" + JsonEscape(act.Details) + "\"" +
                        statePart +
                        ",\"timestamps\":{\"start\":" + _startUnix +
                        "},\"assets\":{\"large_image\":\"" + JsonEscape(act.LargeImage) +
                        "\",\"large_text\":\"Google Antigravity\"},\"instance\":false}},\"nonce\":\"" +
                        Guid.NewGuid().ToString() + "\"}";

                    try
                    {
                        SendFrame(_pipe, 1, payload);
                        int op;
                        string resp = ReadFrame(_pipe, out op);
                        lastKey = key;
                        lastSend = DateTime.Now;
                        UpdateUiState(act.Details, act.State);
                        if (!loggedFirst)
                        {
                            WriteLog("SET_ACTIVITY response: " + resp);
                            loggedFirst = true;
                        }
                        else
                        {
                            WriteLog("Updated activity -> [" + act.Details + "] | [" + act.State + "]");
                        }
                    }
                    catch (Exception ex)
                    {
                        WriteLog("IPC error: " + ex.Message + ". Reconnecting...");
                        ClosePipe();
                        lastKey = "";
                        loggedFirst = false;
                        UpdateUiState("Reconnecting to Discord...", "");
                    }
                }

                _wakeEvent.WaitOne(4000);
            }
        }
    }
}
